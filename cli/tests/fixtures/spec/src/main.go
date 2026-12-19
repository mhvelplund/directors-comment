package main

import (
  "os"

  "github.com/mhvelplund/git-stack/internal/provider/ado"
  "github.com/mhvelplund/git-stack/pkg/protocol"
)

// <dc 0>
func main() {
  // <dc 1/>
  protocol.Serve(ado.Plugin(ado.ExecRunner, ado.NewREST(os.Getenv, ado.ExecRunner)))
}
// </dc 0>
