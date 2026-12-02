FROM golang:1.25-alpine AS builder
WORKDIR /src

COPY go.mod go.sum ./
RUN go mod download

COPY . .
RUN CGO_ENABLED=0 GOOS=linux go build -o /out/webserver .

FROM alpine:3.20
RUN apk add --no-cache ca-certificates
WORKDIR /app
COPY --from=builder /out/webserver .

# Config comes from OCTOFLOW_API_* env vars (or a mounted /app/api-config.yaml)
EXPOSE 19318
# Liveness only: /api/health returns 503 when Postgres/Discord is down, and we
# don't want Swarm restarting the webserver over a database outage.
HEALTHCHECK --interval=30s --timeout=5s CMD wget -q -O /dev/null http://localhost:19318/ || exit 1

ENTRYPOINT ["/app/webserver"]
