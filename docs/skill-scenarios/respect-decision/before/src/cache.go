package cache

// <dc cache-key>
func key(tenant, url string) string {
	return tenant + "|" + url
}

// </dc cache-key>
