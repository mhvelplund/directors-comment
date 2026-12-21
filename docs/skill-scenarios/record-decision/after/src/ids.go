package ids

import "slices"

// <dc canonical>
func canonical(ids []int) int {
	return ids[0]
}

// </dc canonical>

// <dc dedupe>
func dedupe(ids []int) []int {
	out := slices.Clone(ids)
	slices.Sort(out)
	return slices.Compact(out)
}

// </dc dedupe>
