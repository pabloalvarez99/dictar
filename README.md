# dictar

Dictado local en **Rust** para Windows: una alternativa liviana a OpenWhispr (Electron).

**El audio no sale de la máquina.** dictar solo habla con el motor de este equipo: no usa el proxy del sistema y rechaza un `host` que no sea `127.x`.

## Qué hace

1. Arranca `whisper-server` (CPU) con tu modelo GGML.
2. **F9** (configurable) = toggle: grabar mic → otra vez F9 → transcribir → **Ctrl+V** en la app activa.
3. Idioma default: **español**.

## Por qué este diseño

| Pieza | Elección | Motivo |
|-------|----------|--------|
| UI | sin Electron | OpenWhispr carga Chromium+Node+Qdrant; acá solo un `.exe` + motor |
| ASR | `whisper-server` prebuilt | no hace falta CMake/MSVC para compilar whisper.cpp |
| GPU | **CPU only** (`--no-gpu`) | el modelo base corre bien en un procesador i3 |
| Modelo | `ggml-base.bin`, el que descarga OpenWhispr | ~141 MB, buen balance latencia/calidad para dictado ES |
| Hotkey | poll `device_query` | PTT/toggle simple sin event-loop Win32 |

No reimplementamos meetings, notes, diarization, cloud agents. Solo dictado.

## Requisitos

- Windows 10/11
- Micrófono
- Modelo GGML (`%USERPROFILE%\.cache\openwhispr\whisper-models\ggml-base.bin`)
- `whisper-server-win32-x64.exe` (viene con OpenWhispr en `C:\Program Files\OpenWhispr\resources\bin\`)

Si no querés tener OpenWhispr instalado, copiá a una carpeta tuya:

- `whisper-server-win32-x64.exe`
- todos los `ggml*.dll` + `libomp*.dll` del mismo directorio

y actualizá `whisper_server` en config.

## Build

```powershell
git clone https://github.com/pabloalvarez99/dictar
cd dictar
cargo build --release
```

Binario: `target\release\dictar.exe`

## Run

```powershell
.\target\release\dictar.exe
```

La primera corrida crea la configuración en tu carpeta de usuario y muestra la ruta. Si falta el modelo o el motor, dice cuál. En las rutas, `~` es tu carpeta de usuario.

### Si falla la transcripción

La grabación no se borra: dictar muestra dónde quedó. Para transcribirla, cerralo y corré:

```powershell
.\target\release\dictar.exe "ruta\de\la\grabacion.wav"
```

Ese archivo tiene tu voz: borralo cuando ya no lo necesites.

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
- `ggml-medium` solo si tolerás esperar más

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
- [ ] Modelo `small` + vocabulario propio en `prompt`
- [ ] Vulkan para usar la GPU

## Relación con OpenWhispr

OpenWhispr sigue instalado si lo querés para meetings/notes. **dictar** reutiliza su binario de motor y el modelo en cache; no modifica OpenWhispr.
