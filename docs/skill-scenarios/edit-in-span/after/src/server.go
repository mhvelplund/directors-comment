package app

import "time"

// <dc server>
func newServer() *Server {
	srv := &Server{}
	srv.ReadTimeout = 30 * time.Second
	return srv
}

// </dc server>
