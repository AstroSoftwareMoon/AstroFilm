<p align="center"><img src="https://raw.githubusercontent.com/AstroSoftwareMoon/AstroFilm/main/docs/banner.png" width="100%"></p>

## AstroFilm 0.1.0 🌙 — primera versión

Editor de vídeo **escrito en Rust 🦀**, de la familia Astro, con IA local o en la nube.

### Lo principal
- Línea de tiempo multipista con miniaturas, ondas, imán, recortes, fotogramas clave y versiones del montaje.
- Compositor propio: color con ruedas lift/gamma/gain, LUT `.cube`, croma, 8 looks, 9 transiciones (con **Eclipse**, la de la marca) y títulos animados con Outfit.
- Audio: quitar silencios, cortar al ritmo, ducking y normalización EBU R128 (−14 LUFS), todo local.
- **Una edición, todas las pantallas**: exporta 16:9, 9:16, 1:1 y 4:5 a la vez con reencuadre que sigue la acción.
- **IA a tu elección**: copiloto sin conexión, Ollama, Claude (SDK oficial de Rust) o cualquier servidor compatible con OpenAI; transcripción Whisper con subtítulos karaoke.
- **Servidor MCP** y `astrofilm-cli` para automatizar y dejar que un agente edite por ti.
- Sin cuenta, sin telemetría.

### Descargas
| Sistema | Archivo |
| --- | --- |
| Windows (x64) | `astrofilm-v0.1.0-windows-x86_64.zip` |
| macOS Apple Silicon | `astrofilm-v0.1.0-macos-arm64.tar.gz` (incluye `AstroFilm.app`) |
| macOS Intel | `astrofilm-v0.1.0-macos-x86_64.tar.gz` |
| Linux (x64) | `astrofilm-v0.1.0-linux-x86_64.tar.gz` |

Todos los binarios los compila el workflow **Release AstroFilm**. Necesitas **FFmpeg** instalado (`winget install ffmpeg`, `brew install ffmpeg` o `sudo apt install ffmpeg`).

> Primera versión: los binarios no están firmados. En macOS, la primera vez abre la app con clic derecho → Abrir.
