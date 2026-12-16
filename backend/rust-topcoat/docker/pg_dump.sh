#!/bin/sh
# pg_dump of the compose database, for a computer without PostgreSQL:
#   PG_DUMP=docker/pg_dump.sh cargo run -p app-web --bin server
exec docker compose -f "$(dirname "$0")/../docker-compose.yml" exec -T \
    -e "PGPASSWORD=$PGPASSWORD" db pg_dump "$@"
