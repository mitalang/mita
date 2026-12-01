# ESP-IDF integration and environment variables

MITA does not hard-code an ESP-IDF or toolchain path. The ESP32-family
firmware path resolves the installation from environment variables:

| Variable | Meaning | Precedence |
|---|---|---|
| `MITA_IDF_PATH` | ESP-IDF checkout | first |
| `IDF_PATH` | ESP-IDF checkout | fallback |
| `MITA_IDF_TOOLS_PATH` | ESP-IDF tools directory | first |
| `IDF_TOOLS_PATH` | ESP-IDF tools directory | fallback |
| `IDF_PYTHON_ENV_PATH` | Python environment from `install.sh` | standard |
| `MITA_IDF_PY` | custom `idf.py` path | first |
| `<IDF_PATH>/tools/idf.py` | default `idf.py` | fallback |
| `MITA_IDF_PYTHON` | Python interpreter for `idf.py` | optional |

Resolution order:

1. `MITA_IDF_PATH`, then `IDF_PATH`.
2. `MITA_IDF_TOOLS_PATH`, then `IDF_TOOLS_PATH`.
3. `MITA_IDF_PY`, then `<IDF_PATH>/tools/idf.py`.
4. `IDF_PYTHON_ENV_PATH` and `MITA_IDF_PYTHON` are exported to the child
   `idf.py` process.

The resolved paths are exported to `idf.py`, so a checkout installed anywhere
works without editing the MITA source or relying on a global `/opt/esp-idf`.

```bash
export IDF_PATH="$HOME/toolchains/esp-idf"
export IDF_TOOLS_PATH="$HOME/.espressif"
. "$IDF_PATH/export.sh"

mita sada --target esp32c3 app.mita -o build
```

Without `--emit-object`, `mita sada --target esp32c3 app.mita -o build`:

1. resolves ESP-IDF from the environment,
2. emits the MITA object with `llc`,
3. generates an ESP-IDF project (`CMakeLists.txt`, `main/`, `sdkconfig.defaults`),
4. runs `idf.py set-target esp32c3 build`.

The generated project compiles `runtime/mita_runtime.c` with `MITA_ESP_IDF=1`;
POSIX-only system features (sockets, TLS, FFI, `dlopen`, syscalls) are excluded.

Object-only output does not need ESP-IDF:

```bash
mita sada --target esp32c3 --emit-object app.mita -o app.o
```
