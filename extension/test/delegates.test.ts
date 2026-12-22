import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import * as path from "node:path";
import { test } from "node:test";
import { DcError, type DelegateInfo } from "../src/dc.ts";
import {
  assetUrls,
  DelegateDirs,
  delegateDirList,
  download,
  expectedSha256,
  manualInstall,
  pruneOldVersions,
  missingDelegateNotice,
  storageDir,
  verify,
} from "../src/delegates.ts";

const BASE = "https://github.com/mhvelplund/directors-comment/releases/download/v0.3.0";
const info = (over: Partial<DelegateInfo> = {}): DelegateInfo => ({
  name: "dc-rust",
  language: "rust",
  version: "0.3.0",
  asset: "dc-rust-x86_64-unknown-linux-musl",
  url: `${BASE}/dc-rust-x86_64-unknown-linux-musl`,
  ...over,
});
const sha = (b: Uint8Array) => createHash("sha256").update(b).digest("hex");
const BYTES = new TextEncoder().encode("#!/bin/sh\necho delegate\n");

/** Answers each URL from a table; unknown URLs are 404. Records every URL asked for, and the options of each call. */
function fakeFetch(table: Record<string, Uint8Array | string>) {
  const asked: string[] = [];
  const inits: (RequestInit | undefined)[] = [];
  const fetcher = (async (input: string | URL | Request, init?: RequestInit) => {
    const url = String(input);
    asked.push(url);
    inits.push(init);
    const body = table[url];
    if (body === undefined) return new Response("not found", { status: 404, statusText: "Not Found" });
    return new Response(body as BodyInit, { status: 200 });
  }) as typeof fetch;
  return { fetcher, asked, inits };
}

/** An in-memory file system with the calls download may use. Records the calls in order as `op path`. */
function fakeFs(seed: Record<string, Uint8Array> = {}, fail: { rename?: boolean } = {}) {
  const files = new Map<string, Uint8Array>(Object.entries(seed));
  const modes = new Map<string, number>();
  const dirs: string[] = [];
  const calls: string[] = [];
  const fs = {
    mkdir: async (p: unknown) => (calls.push(`mkdir ${p}`), dirs.push(String(p)), undefined),
    writeFile: async (p: unknown, data: unknown) => (calls.push(`writeFile ${p}`), void files.set(String(p), data as Uint8Array)),
    rm: async (p: unknown) => (calls.push(`rm ${p}`), void files.delete(String(p))),
    chmod: async (p: unknown, mode: unknown) => (calls.push(`chmod ${p}`), void modes.set(String(p), Number(mode))),
    rename: async (from: unknown, to: unknown) => {
      calls.push(`rename ${from} ${to}`);
      if (fail.rename) throw new Error("EBUSY: the file is in use");
      const data = files.get(String(from));
      if (data === undefined) throw new Error(`ENOENT: ${from}`);
      files.delete(String(from));
      files.set(String(to), data);
      const mode = modes.get(String(from));
      if (mode !== undefined) (modes.delete(String(from)), modes.set(String(to), mode));
    },
  } as unknown as Parameters<typeof download>[3];
  return { fs, files, modes, dirs, calls };
}

test("assetUrls_derives_sums_beside_the_asset", () => {
  const u = assetUrls(info());
  assert.equal(u.asset, `${BASE}/dc-rust-x86_64-unknown-linux-musl`);
  assert.equal(u.sums, `${BASE}/SHA256SUMS`);
});

test("expectedSha256_finds_the_line_and_handles_a_star", () => {
  const a = "a".repeat(64);
  const b = "B".repeat(64);
  const sums = `${a}  dc-x86_64-pc-windows-msvc.exe\r\n${b} *dc-rust-x86_64-pc-windows-msvc.exe\n${"c".repeat(64)}  dc-rust-x86_64-unknown-linux-musl\n`;
  assert.equal(expectedSha256(sums, "dc-rust-x86_64-pc-windows-msvc.exe"), "b".repeat(64));
  assert.equal(expectedSha256(sums, "dc-x86_64-pc-windows-msvc.exe"), a);
  assert.equal(expectedSha256(sums, "dc-rust-x86_64-unknown-linux-musl"), "c".repeat(64));
  assert.equal(expectedSha256(sums, "dc-go-x86_64-unknown-linux-musl"), undefined);
  assert.equal(expectedSha256(`${"a".repeat(63)}  dc-x\n`, "dc-x"), undefined); // not a sha256
});

test("verify_rejects_a_flipped_byte", () => {
  const good = sha(BYTES);
  assert.ok(verify(BYTES, good));
  assert.ok(verify(BYTES, good.toUpperCase()));
  const flipped = BYTES.slice();
  flipped[3] ^= 1;
  assert.ok(!verify(flipped, good));
});

test("storageDir is per version under the global storage", () => {
  assert.equal(storageDir("/g", "0.3.0"), path.join("/g", "delegates", "0.3.0"));
});

test("delegateDirList puts ours first and keeps the user's directories", () => {
  assert.equal(delegateDirList(["/ours"], undefined, ":"), "/ours");
  assert.equal(delegateDirList(["/ours"], "", ":"), "/ours");
  assert.equal(delegateDirList(["C:\\a", "C:\\b"], "D:\\x;E:\\y", ";"), "C:\\a;C:\\b;D:\\x;E:\\y");
});

test("DelegateDirs starts with the extension's dc version and learns the version dc reports", () => {
  const d = new DelegateDirs("/g", "0.3.0");
  assert.deepEqual(d.dirs(), [path.join("/g", "delegates", "0.3.0")]);
  assert.ok(!d.learn("0.3.0")); // already known
  assert.ok(d.learn("0.2.0")); // dc.path points at another release: its directory comes first
  assert.ok(!d.learn("0.2.0"));
  assert.ok(!d.learn("0.4.0-dev")); // no release, so no directory worth adding
  assert.ok(!d.learn("../../x"));
  assert.deepEqual(d.dirs(), [path.join("/g", "delegates", "0.2.0"), path.join("/g", "delegates", "0.3.0")]);
});

test("download_writes_and_chmods_on_a_match", async () => {
  for (const asset of ["dc-rust-x86_64-unknown-linux-musl", "dc-rust-x86_64-pc-windows-msvc.exe"]) {
    const i = info({ asset, url: `${BASE}/${asset}` });
    const { fetcher, asked, inits } = fakeFetch({ [i.url]: BYTES, [`${BASE}/SHA256SUMS`]: `${sha(BYTES)}  ${asset}\n` });
    const f = fakeFs();
    const dir = path.join("/g", "delegates", "0.3.0");
    const got = await download(i, dir, fetcher, f.fs);
    const want = path.join(dir, asset.endsWith(".exe") ? "dc-rust.exe" : "dc-rust");
    assert.equal(got, want);
    assert.deepEqual([...f.files.keys()], [want]);
    assert.deepEqual(f.files.get(want), BYTES);
    assert.equal(f.modes.get(want), 0o755);
    assert.ok(f.dirs.includes(dir));
    assert.deepEqual(asked.sort(), [`${BASE}/SHA256SUMS`, i.url].sort());
    // Written beside the target and renamed into place, so dc never sees a half-written delegate.
    const tmp = `${want}.tmp`;
    assert.deepEqual(f.calls, [`mkdir ${dir}`, `writeFile ${tmp}`, `chmod ${tmp}`, `rename ${tmp} ${want}`]);
    // Neither download can hang for ever.
    assert.equal(inits.length, 2);
    for (const init of inits) assert.ok(init?.signal instanceof AbortSignal, "fetch was called without a timeout signal");
  }
});

test("download removes the temporary file when the install fails", async () => {
  const i = info();
  const { fetcher } = fakeFetch({ [i.url]: BYTES, [`${BASE}/SHA256SUMS`]: `${sha(BYTES)}  ${i.asset}\n` });
  const f = fakeFs({}, { rename: true });
  await assert.rejects(download(i, "/d", fetcher, f.fs), (e: unknown) => e instanceof DcError && e.message.includes("EBUSY"));
  assert.equal(f.files.size, 0, [...f.files.keys()].join(", "));
  assert.ok(f.calls.includes(`rm ${path.join("/d", "dc-rust")}.tmp`), f.calls.join("\n"));
});

test("download_deletes_and_throws_on_a_mismatch", async () => {
  const i = info();
  const { fetcher } = fakeFetch({ [i.url]: BYTES, [`${BASE}/SHA256SUMS`]: `${"0".repeat(64)}  ${i.asset}\n` });
  const dir = "/g/delegates/0.3.0";
  const f = fakeFs({ [path.join(dir, "dc-rust")]: new Uint8Array([1, 2]) }); // a partial file from an earlier attempt
  // Nothing may be written before the checksum is known to match.
  (f.fs as { writeFile: unknown }).writeFile = async (p: unknown) => assert.fail(`wrote ${p} before verifying`);
  await assert.rejects(download(i, dir, fetcher, f.fs), (e: unknown) => {
    assert.ok(e instanceof DcError);
    assert.equal(e.kind, "failed");
    assert.equal(e.message, `checksum mismatch for ${i.asset}`);
    return true;
  });
  assert.equal(f.files.size, 0);
  assert.equal(f.modes.size, 0);
});

test("download refuses an asset that SHA256SUMS does not list", async () => {
  const i = info();
  const { fetcher } = fakeFetch({ [i.url]: BYTES, [`${BASE}/SHA256SUMS`]: `${sha(BYTES)}  dc-go-x86_64-unknown-linux-musl\n` });
  const f = fakeFs();
  await assert.rejects(download(i, "/d", fetcher, f.fs), (e: DcError) => e.kind === "failed" && e.message.includes("SHA256SUMS"));
  assert.equal(f.files.size, 0);
});

test("download_for_a_dev_version_throws_without_fetching", async () => {
  for (const version of ["0.3.0-dev", ""]) {
    const { fetcher, asked } = fakeFetch({});
    const f = fakeFs();
    await assert.rejects(download(info({ version }), "/d", fetcher, f.fs), (e: DcError) => e instanceof DcError && e.kind === "failed");
    assert.deepEqual(asked, []);
    assert.equal(f.files.size, 0);
  }
});

test("download_rejects_a_hostile_asset_or_url", async () => {
  const hostile: Partial<DelegateInfo>[] = [
    { asset: "../dc-rust-x86_64-unknown-linux-musl", url: `${BASE}/../dc-rust-x86_64-unknown-linux-musl` },
    { asset: "dc-rust/../../evil", url: `${BASE}/dc-rust/../../evil` },
    { asset: "/etc/dc-rust", url: `${BASE}//etc/dc-rust` },
    { asset: "C:\\Windows\\dc-rust.exe", url: `${BASE}/C:\\Windows\\dc-rust.exe` },
    { asset: "evil-rust-x86_64-unknown-linux-musl", url: `${BASE}/evil-rust-x86_64-unknown-linux-musl` },
    { url: "https://evil.example/dc-rust-x86_64-unknown-linux-musl" },
    { url: "http://github.com/mhvelplund/directors-comment/releases/download/v0.3.0/dc-rust-x86_64-unknown-linux-musl" },
    { url: "https://github.com.evil.example/dc-rust-x86_64-unknown-linux-musl" },
    { url: `${BASE}/dc-go-x86_64-unknown-linux-musl` }, // the URL names a different file than the asset
    { url: "https://github.com@evil.example/mhvelplund/directors-comment/releases/download/v0.3.0/dc-rust-x86_64-unknown-linux-musl" },
    { url: "https://github.com/someone-else/directors-comment/releases/download/v0.3.0/dc-rust-x86_64-unknown-linux-musl" },
    { url: "https://github.com/mhvelplund/other-repo/releases/download/v0.3.0/dc-rust-x86_64-unknown-linux-musl" },
    { url: "https://github.com/mhvelplund/directors-comment/releases/download/v9.9.9/dc-rust-x86_64-unknown-linux-musl" }, // another version
    { url: "https://github.com/mhvelplund/directors-comment/raw/main/dc-rust-x86_64-unknown-linux-musl" },
    { name: "../../dc-rust" },
    { name: "dc-go" }, // the name does not match the language
    { language: "rust; rm -rf ~", name: "dc-rust; rm -rf ~" },
    { version: "0.3.0/../../x" },
  ];
  for (const over of hostile) {
    const { fetcher, asked } = fakeFetch({});
    const f = fakeFs();
    await assert.rejects(
      download(info(over), "/d", fetcher, f.fs),
      (e: unknown) => e instanceof DcError && e.kind === "failed",
      JSON.stringify(over),
    );
    assert.deepEqual(asked, [], JSON.stringify(over));
    assert.equal(f.files.size, 0);
  }
});

test("download_404_is_a_failure_naming_the_url", async () => {
  const i = info();
  const { fetcher } = fakeFetch({ [`${BASE}/SHA256SUMS`]: `${sha(BYTES)}  ${i.asset}\n` });
  const f = fakeFs();
  await assert.rejects(download(i, "/d", fetcher, f.fs), (e: unknown) => {
    assert.ok(e instanceof DcError);
    assert.equal(e.kind, "failed");
    assert.ok(e.message.includes(i.url), e.message);
    assert.ok(e.message.includes("404"), e.message);
    return true;
  });
  assert.equal(f.files.size, 0);
});

test("download turns a network error into a DcError", async () => {
  const fetcher = (async () => {
    throw new TypeError("fetch failed");
  }) as typeof fetch;
  await assert.rejects(download(info(), "/d", fetcher, fakeFs().fs), (e: DcError) => e instanceof DcError && e.message.includes("fetch failed"));
});

test("manualInstall names the version and language for the platform", () => {
  assert.equal(
    manualInstall(info(), "linux"),
    "curl -fsSL https://raw.githubusercontent.com/mhvelplund/directors-comment/main/scripts/install.sh | sh -s -- v0.3.0 rust",
  );
  assert.equal(
    manualInstall(info(), "win32"),
    "& ([scriptblock]::Create((irm https://raw.githubusercontent.com/mhvelplund/directors-comment/main/scripts/install.ps1))) -Version v0.3.0 -Delegate rust",
  );
});

test("missingDelegateNotice says why comments are not read", () => {
  const linux = missingDelegateNotice(info(), "linux");
  assert.equal(
    linux,
    `Comments in rust files are not read: dc-rust is not installed. To install it, run: ${manualInstall(info(), "linux")}`,
  );
  const dev = missingDelegateNotice(info({ version: "0.4.0-dev" }), "linux");
  assert.match(dev, /^Comments in rust files are not read: dc-rust is not installed\. /);
  assert.match(dev, /DC_DELEGATE_DIR or PATH/);
  assert.ok(!dev.includes("curl"), dev);
  // Fields that fail the checks are not echoed into a command to run.
  const hostile = missingDelegateNotice(info({ language: "rust; rm -rf ~", name: "dc-rust; rm -rf ~" }), "linux");
  assert.ok(hostile.length > 0 && !hostile.includes("rm -rf"), hostile);
});

/** A folder tree: a path maps to its entries; a file has no entry. */
function fakeTree(tree: Record<string, string[]>, failRm: string[] = []) {
  const fs = {
    readdir: async (p: unknown) => {
      const e = tree[String(p)];
      if (!e) throw new Error(`ENOTDIR: ${p}`);
      return [...e];
    },
    rm: async (p: unknown) => {
      if (failRm.includes(String(p))) throw new Error("EBUSY");
      const dir = path.dirname(String(p));
      tree[dir] = (tree[dir] ?? []).filter((n) => n !== path.basename(String(p)));
    },
    rmdir: async (p: unknown) => {
      if ((tree[String(p)] ?? []).length > 0) throw new Error("ENOTEMPTY");
      delete tree[String(p)];
    },
  } as unknown as Parameters<typeof pruneOldVersions>[2];
  return { fs, tree };
}

const D = path.join("/g", "delegates");

test("pruneOldVersions removes the delegate from older versions and the folders it empties", async () => {
  const t = fakeTree({
    [D]: ["0.9.0", "1.0.0", "1.0.1", "latest", "notes.txt"],
    [path.join(D, "0.9.0")]: ["dc-rust.exe"],
    [path.join(D, "1.0.0")]: ["dc-rust.exe", "dc-go.exe"],
    [path.join(D, "1.0.1")]: ["dc-rust.exe"],
    [path.join(D, "latest")]: ["dc-rust.exe"],
  });
  const removed = await pruneOldVersions("/g", info({ version: "1.0.1" }), t.fs);
  assert.deepEqual(removed, [path.join(D, "0.9.0", "dc-rust.exe"), path.join(D, "1.0.0", "dc-rust.exe")]);
  assert.equal(t.tree[path.join(D, "0.9.0")], undefined); // emptied, so removed
  assert.deepEqual(t.tree[path.join(D, "1.0.0")], ["dc-go.exe"]); // another language's delegate keeps its folder
  assert.deepEqual(t.tree[path.join(D, "1.0.1")], ["dc-rust.exe"]); // the current version is untouched
  assert.deepEqual(t.tree[path.join(D, "latest")], ["dc-rust.exe"]); // not a release version: not ours
});

test("pruneOldVersions handles the bare name, a missing delegates folder and a file in use", async () => {
  const bare = fakeTree({ [D]: ["1.0.0"], [path.join(D, "1.0.0")]: ["dc-rust"] });
  assert.deepEqual(await pruneOldVersions("/g", info({ version: "1.0.1" }), bare.fs), [path.join(D, "1.0.0", "dc-rust")]);
  assert.deepEqual(await pruneOldVersions("/g", info(), fakeTree({}).fs), []);
  const busy = fakeTree({ [D]: ["1.0.0"], [path.join(D, "1.0.0")]: ["dc-rust.exe"] }, [path.join(D, "1.0.0", "dc-rust.exe")]);
  assert.deepEqual(await pruneOldVersions("/g", info({ version: "1.0.1" }), busy.fs), []);
});

test("missingDelegateNotice says a broken delegate could not be started, and why", () => {
  const notice = missingDelegateNotice(info({ broken: true, reason: "dc-rust: exited (found on PATH: /shims/dc-rust)" }), "linux");
  assert.match(notice, /^Comments in rust files are not read: the dc-rust found on PATH could not be started\. /);
  assert.match(notice, /Download Missing Language Delegate/);
  assert.match(notice, /found on PATH: \/shims\/dc-rust/);
  assert.ok(!notice.includes("is not installed") && !notice.includes("curl"), notice);
});

test("missingDelegateNotice keeps the reason for a broken delegate of a development build", () => {
  const notice = missingDelegateNotice(info({ version: "0.4.0-dev", broken: true, reason: "found on PATH: /shims/dc-rust" }), "linux");
  assert.match(notice, /put it in a directory on DC_DELEGATE_DIR\. dc said: found on PATH: \/shims\/dc-rust$/);
});
