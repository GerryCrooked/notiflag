#!/usr/bin/env python3
"""Minimal stand-in for the Entra ID sign-in and Microsoft Graph, for entra-test.sh.

  fake-entra.py --port 18090 --dir <folder>

<folder>/tenant.json  {"tenant", "client_id", "users": [{"id","displayName","userPrincipalName"}],
                       "groups": [{"id","displayName","members": [user or group ids]}]}
<folder>/jwks.json    the tenant's signing keys, as the server fetches them
<folder>/deny         while this file exists, the app's sign-in is refused (its text is the error)
"""
import argparse
import json
import os
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, unquote, urlparse

args = argparse.ArgumentParser()
args.add_argument("--port", type=int, required=True)
args.add_argument("--dir", required=True)
opts = args.parse_args()


def load(name):
    with open(os.path.join(opts.dir, name), encoding="utf-8") as f:
        return json.load(f)


def transitive(tenant, group_id):
    """User ids in a group, through nested groups as well."""
    groups = {g["id"]: g for g in tenant["groups"]}
    seen, users, queue = set(), [], [group_id]
    while queue:
        current = queue.pop()
        if current in seen:
            continue
        seen.add(current)
        if current in groups:
            queue.extend(groups[current]["members"])
        else:
            users.append(current)
    return users


class Entra(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def reply(self, code, body):
        data = json.dumps(body).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def missing(self):
        self.reply(404, {"error": {"code": "Request_ResourceNotFound", "message": "Resource does not exist"}})

    def do_POST(self):
        tenant = load("tenant.json")
        form = parse_qs(self.rfile.read(int(self.headers.get("Content-Length", "0"))).decode())
        if urlparse(self.path).path != f"/{tenant['tenant']}/oauth2/v2.0/token":
            return self.missing()
        deny = os.path.join(opts.dir, "deny")
        if os.path.exists(deny):
            with open(deny, encoding="utf-8", newline="") as f:
                return self.reply(401, {"error": "invalid_client", "error_description": f.read()})
        signed = form.get("client_assertion", [""])[0].count(".") == 2
        if form.get("client_id") != [tenant["client_id"]] or not signed:
            return self.reply(401, {"error": "invalid_client", "error_description": "AADSTS7000215: no assertion"})
        self.reply(200, {"token_type": "Bearer", "expires_in": 3600, "access_token": "graph-token"})

    def do_GET(self):
        tenant = load("tenant.json")
        url = urlparse(self.path)
        query = {k: v[0] for k, v in parse_qs(url.query).items()}
        if url.path == f"/{tenant['tenant']}/discovery/v2.0/keys":
            return self.reply(200, load("jwks.json"))
        if self.headers.get("Authorization") != "Bearer graph-token":
            return self.reply(401, {"error": {"message": "Access token is empty or wrong"}})
        parts = unquote(url.path).strip("/").split("/")
        if len(parts) < 2 or parts[0] != "v1.0" or parts[1] not in ("groups", "users"):
            return self.missing()
        rows = tenant[parts[1]]
        if len(parts) == 2:
            if "$search" in query:
                # Graph refuses $search without this header.
                if self.headers.get("ConsistencyLevel") != "eventual":
                    return self.reply(400, {"error": {"message": "ConsistencyLevel header required"}})
                text = query["$search"].split('"')[1].split(":", 1)[1].lower()
                rows = [r for r in rows if text in r["displayName"].lower()]
            return self.reply(200, {"value": rows})
        row = next((r for r in rows if r["id"] == parts[2]), None)
        if row is None:
            return self.missing()
        if len(parts) == 3:
            return self.reply(200, row)
        if parts[3:] == ["transitiveMembers", "microsoft.graph.user"]:
            ids = transitive(tenant, parts[2])
            return self.reply(200, {"value": [u for u in tenant["users"] if u["id"] in ids]})
        self.missing()


ThreadingHTTPServer(("127.0.0.1", opts.port), Entra).serve_forever()
