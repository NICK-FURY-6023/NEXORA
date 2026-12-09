# Native plugin development

`lavalink-rs` discovers native shared libraries in
`lavalink.server.plugins.directory`. The loader currently implements ABI v1:
a plugin provides metadata and may receive commands and node lifecycle events.

## ABI v1

Export a global symbol named `lavalink_rs_plugin_v1`:

```c
#include <stddef.h>

typedef struct {
    unsigned int abi_version;
    const char *manifest_json;
    const char *(*handle_command)(const char *command_json);
} lavalink_rs_plugin_v1;

__attribute__((visibility("default")))
const lavalink_rs_plugin_v1 lavalink_rs_plugin_v1 = {
    1,
    "{\"name\":\"example\",\"version\":\"0.1.0\",\"description\":\"Example plugin\",\"capabilities\":[\"commands\",\"events\"]}",
    example_handle_command
};
```

The manifest is JSON with this shape:

```json
{
  "name": "example",
  "version": "0.1.0",
  "description": "Example plugin",
  "capabilities": ["commands", "events"]
}
```

Supported capability names are `source`, `filter`, `events`, `commands`, and
`metrics`.

## Commands

If `handle_command` is present, the host passes one UTF-8 JSON string and
expects a newly allocated UTF-8 JSON string in return. The plugin must export
`lavalink_rs_free` so the host can release that allocation:

```c
__attribute__((visibility("default")))
void lavalink_rs_free(char *value) {
    free(value);
}
```

The command payload has this shape:

```json
{
  "name": "status",
  "arguments": {
    "detail": true
  }
}
```

The return value may be any JSON value.

## Events

Event-capable plugins receive the node's track/player lifecycle events after
the corresponding Lavalink event is published. ABI v1 does not yet expose
dynamic source registration, PCM-filter registration, or a WASM sandbox.

## Build and install

Build a shared library and copy it into the configured plugin directory:

```bash
cc -shared -fPIC -o example.so example.c
cp example.so /opt/lavalink-rs/plugins/
```

Restart the node to discover the plugin. Duplicate plugin names are rejected
at startup.
