# Run locally in browser with hot-reload

## Basic usage

From the repository root, with the builder image (it has Node):

```bash
cp main/http_server/axe-os/proxy.conf.json.example main/http_server/axe-os/proxy.conf.json
# set the miner's address in proxy.conf.json, then:
docker run --rm -it -p 127.0.0.1:4200:4200 -v "$PWD":/home/builder/project \
  -w /home/builder/project/main/http_server/axe-os shufps/esp-idf-builder-rs:5.3.6 \
  bash -c 'npm install && npx ng serve --host 0.0.0.0 --proxy-config proxy.conf.json --poll 2000'
```

It serves the web UI on `http://localhost:4200` and reloads it on every
change; `/api` goes to the miner. `--poll` makes the file watcher see
changes through the Docker volume. `proxy.conf.json` is not committed.

## Proxy config

The proxy conf is used to redirect `/api` calls to the API of your testing devices, like:
```json
{
  "/api": {
    "target": "http://192.168.0.161",
    "secure": false
  }
}
```
