package app

import "time"

// <dc server>
func newServer() *Server {
	srv := &Server{}
	srv.ReadTimeout = 5 * time.Second
	return srv
}

// </dc server>
