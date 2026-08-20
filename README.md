# dictar

Dictado local personal en **Rust** — alternativa liviana a OpenWhispr (Electron) en este PC.

**100% offline.** Audio no sale de la máquina.

## Qué hace

1. Arranca `whisper-server` (CPU) con tu modelo GGML.
2. **F9** (configurable) = toggle: grabar mic → soltar toggle → transcribir → **Ctrl+V** en la app activa.
3. Idioma default: **español**.

## Por qué este diseño (eficiente en *este* hardware)

| Pieza | Elección | Motivo |
|-------|----------|--------|
| UI | sin Electron | OpenWhispr carga Chromium+Node+Qdrant; acá solo un `.exe` + motor |
| ASR | `whisper-server` prebuilt | no hace falta CMake/MSVC para compilar whisper.cpp |
| GPU | **CPU only** (`--no-gpu`) | GTX 1050 Ti 4 GB con historial de inestabilidad; base corre bien en i3+RAM |
| Modelo | `ggml-base.bin` ya en cache OpenWhispr | ~141 MB, buen balance latencia/calidad para dictado ES |
| Hotkey | poll `device_query` | PTT/toggle simple sin event-loop Win32 |

No reimplementamos meetings, notes, diarization, cloud agents. Solo dictado.

## Requisitos

- Windows 10/11
- Micrófono
- Modelo GGML (ya: `%USERPROFILE%\.cache\openwhispr\whisper-models\ggml-base.bin`)
- `whisper-server-win32-x64.exe` (viene con OpenWhispr en `C:\Program Files\OpenWhispr\resources\bin\`)

Si desinstalás OpenWhispr, copiá a `D:\Tools\dictar\engine\`:

- `whisper-server-win32-x64.exe`
- todos los `ggml*.dll` + `libomp*.dll` del mismo directorio

y actualizá `whisper_server` en config.

## Build

```powershell
cd "D:\Respaldo Proyectos\GitHub\06-scratch\dictar"
cargo build --release
```

Binario: `target\release\dictar.exe`

## Run

```powershell
.\target\release\dictar.exe
```

Primera corrida copia `config.default.toml` → `%APPDATA%\dictar\config.toml`.

### Atajos

| Acción | Default |
|--------|---------|
| Toggle grabar / transcribir | `F9` |
| Salir | `Ctrl+C` |

### Config útil

```toml
hotkey = "F9"          # F8, F10, Pause, RControl, RAlt…
language = "es"
threads = 6
auto_paste = true
prompt = "…"           # vocab / estilo
```

Modelos más grandes (si querés más calidad, más lentos en CPU):

- `ggml-small.bin` / `ggml-small-q5_1.bin`
- `ggml-medium` solo si tolerás latencia alta en este i3

## Flujo

```
F9 → cpal mic → WAV 16 kHz mono
   → POST http://127.0.0.1:8178/inference
   → cleanup ES → clipboard → Ctrl+V
```

## Logs

```powershell
$env:RUST_LOG="dictar=debug,whisper-server=debug"
.\target\release\dictar.exe
```

## Roadmap opcional

- [ ] Icono de bandeja (tray)
- [ ] Hold-to-talk además de toggle
- [ ] Comando `dictar file audio.wav`
- [ ] Modelo `small` + prompt vocab FarmaciaCompare
- [ ] Vulkan backend *si* la 1050 Ti queda estable

## Relación con OpenWhispr

OpenWhispr sigue instalado si lo querés para meetings/notes. **dictar** reutiliza su binario de motor y el modelo en cache; no modifica OpenWhispr.
