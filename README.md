<p align="center"><img src="docs/banner.png" alt="AstroFilm" width="100%"></p>

<p align="center"><img src="docs/logo.png" alt="Logo de AstroFilm" width="140"></p>

<h1 align="center">AstroFilm</h1>

<p align="center">
  <b>Editor de vídeo escrito en Rust 🦀, con IA local o en la nube.</b><br>
  De la familia <b>Astro</b>: la luna, el degradado morado → magenta y cero rastreo.
</p>

<p align="center">
  <a href="https://github.com/AstroSoftwareMoon/AstroFilm/releases/latest"><img alt="Descargar" src="https://img.shields.io/github/v/release/AstroSoftwareMoon/AstroFilm?label=descargar&color=d900e6"></a>
  <img alt="Hecho en Rust" src="https://img.shields.io/badge/hecho%20en-Rust-ff0aa0?logo=rust">
  <img alt="Windows · macOS · Linux" src="https://img.shields.io/badge/Windows%20·%20macOS%20·%20Linux-7a00ff">
  <img alt="Licencia GPL-3.0" src="https://img.shields.io/badge/licencia-GPL--3.0-b98cff">
</p>

> **100 % en Rust.** El núcleo de edición, el compositor de imagen, el mezclador
> de audio, el análisis (silencios, ritmo, sonoridad, escenas), la IA, la línea
> de comandos y la interfaz están escritos en Rust. FFmpeg solo se usa como
> programa externo para leer y escribir archivos.

## En imágenes

<p align="center"><img src="docs/media/principal.png" alt="AstroFilm: el copiloto ha quitado silencios, cortado al ritmo, puesto transiciones Eclipse, un look y un título" width="100%"></p>

<p align="center">
  <img src="docs/media/titulo.gif" alt="Título con el degradado de la marca y animación pop" width="49%">
  <img src="docs/media/eclipse.gif" alt="La transición Eclipse, propia de AstroFilm" width="49%">
</p>

<p align="center">
  <img src="docs/media/vertical.png" alt="Vista previa vertical 9:16 con reencuadre automático" width="49%">
  <img src="docs/media/color.png" alt="Corrección de color con ruedas lift, gamma y gain" width="49%">
  <img src="docs/media/exportar.png" alt="Exportar a la vez en 16:9, 9:16, 1:1 y 4:5" width="49%">
  <img src="docs/media/audio.png" alt="Audio: normalizar a −14 LUFS y ducking automático" width="49%">
  <img src="docs/media/paleta.png" alt="Paleta de comandos que también habla con la IA" width="49%">
  <img src="docs/media/ajustes.png" alt="Ajustes de IA y el panel Dónde se conecta AstroFilm" width="49%">
</p>

<p align="center">
  <img src="docs/media/vertical.gif" alt="Exportación vertical que sigue la acción" width="180">
  <img src="docs/media/bienvenida.png" alt="Pantalla de bienvenida" width="560">
</p>

*Las capturas son de la app real ejecutándose; los vídeos usan los medios
sintéticos de la demo (`✨ Probar la demo`), generados con FFmpeg y sin
derechos de autor.*

## Por qué otro editor

Antes de empezar investigamos DaVinci Resolve, Premiere Pro, Final Cut Pro,
CapCut, Descript, Kdenlive, Shotcut, OpenShot y Olive
([informe completo con fuentes](docs/INVESTIGACION.md)). Lo que más se repite:

| Lo que falla en otros | Lo que hace AstroFilm |
| --- | --- |
| La IA (subtítulos, quitar silencios, vertical) es de pago y te obliga a subir los vídeos a su nube. | **Análisis local gratis** y **copiloto sin conexión**. La IA generativa es opcional y la eliges tú: Ollama en tu PC, Claude o cualquier servidor compatible con OpenAI. |
| Condiciones de uso con licencias amplias sobre lo que subes. | **Sin cuenta, sin telemetría.** Panel «Dónde se conecta AstroFilm». A un modelo solo le llega la estructura del montaje, nunca imágenes ni audio. |
| Exigen GPU dedicada, solo Mac o no existen en Linux; códecs cojos en Linux. | **Rust + compositor por CPU en paralelo**: Windows, macOS y Linux sin GPU dedicada, con los códecs de tu FFmpeg. |
| Proyectos en binarios opacos. | **`.astrofilm` en JSON legible**: versionable con git y comprensible para una IA. |
| Nada se puede automatizar. | **`astrofilm-cli`** y **servidor MCP** para que Claude u otro agente editen por ti. |
| Para TikTok/Reels hay que rehacer el montaje. | **Una edición, todas las pantallas**: 16:9, 9:16, 1:1 y 4:5 a la vez, con reencuadre que sigue la acción. |
| El sonido queda a ojo. | **EBU R128 real**, **ducking** automático y limitador. |
| Probar dos montajes = duplicar el proyecto. | **Versiones** dentro del mismo proyecto. |
| Los editores libres se cuelgan. | Rust (sin fallos de memoria), núcleo independiente de la interfaz y **62 pruebas automáticas**. |

## Funciones

### Edición
- Línea de tiempo multipista con miniaturas, formas de onda, **imán**, recorte por los bordes, arrastrar entre pistas y soltar desde la biblioteca o el explorador de archivos.
- Cortar, borrar, **borrar con rizo**, duplicar, *slip*, cerrar huecos, velocidad (0,05×–20×), inverso, fundidos.
- **Fotogramas clave** en posición, escala, giro, opacidad, volumen y desenfoque, con curvas (suave, muelle…).
- Deshacer/rehacer ilimitado; **paleta de comandos** (Ctrl+K) que también entiende lenguaje natural.
- **Versiones** del montaje («órbitas») y autoguardado.
- Proxies 540p para editar 4K en equipos modestos.

### Imagen
- Compositor propio con 7 modos de fusión, recorte, rotación y capas de ajuste.
- Color: exposición, contraste, saturación, **vivacidad**, temperatura, matiz, sombras y altas luces, **ruedas lift/gamma/gain**, **LUT .cube** y 8 *looks* (Astro, Cine, Verano, Invierno, B/N, Película, Vivo, Noche).
- Croma (pantalla verde/azul) con supresión de reflejos, desenfoque, enfoque, viñeta, pixelado, aberración cromática, grano y espejo.
- **9 transiciones**, entre ellas **Eclipse**: una luna creciente con halo magenta que es la firma de la casa.
- Títulos con la tipografía **Outfit**, degradados, contorno, sombra, caja de fondo y animaciones (fundido, máquina de escribir, subir, *pop*, **karaoke**).

### Audio
- Mezcla en tiempo real con el reloj del audio mandando sobre la imagen.
- **Quitar silencios** (respeta la música y los planos de recurso), **ducking**, **normalizar a −14 LUFS** (EBU R128 / BS.1770-4 con pico real).
- **Detección de ritmo** (BPM y pulsos) y **cortar al ritmo**.

### IA ([guía completa](docs/IA.md))
- **Copiloto local**: «quita los silencios, corta al ritmo, transiciones eclipse y pon un título «Verano»» funciona sin internet.
- **Claude** con el SDK oficial de Anthropic para Rust (`claude-opus-5-5` por defecto, con respaldo en el servidor).
- **Ollama, LM Studio, llama.cpp, OpenRouter, OpenAI…** por la API compatible con OpenAI.
- **Transcripción** con cualquier servidor Whisper → **subtítulos karaoke** y exportación **SRT**.
- **Servidor MCP**: Claude Desktop o Claude Code pueden abrir, editar, ver fotogramas y exportar tus proyectos.
- Cada petición a la IA es **una sola entrada del historial**: Ctrl+Z y vuelta atrás.

### Análisis local (sin nube)
Detección de **escenas**, **reencuadre** inteligente, **igualar color** entre planos, silencios, ritmo, sonoridad y formas de onda.

### Exportar
MP4 (H.264, H.265, AV1), MOV ProRes 422 HQ, WebM VP9, GIF con paleta optimizada y WAV. Cola de exportación, varios formatos a la vez y subtítulos `.srt` opcionales.

## Ideas propias

- **Eclipse**, la transición de la marca.
- **Una edición, todas las pantallas** con reencuadre que sigue la acción.
- **Copiloto sin conexión** que entiende órdenes encadenadas en español.
- **La paleta de comandos es también el chat**: escribe lo que quieras y, si no es un comando, se lo pasa a la IA.
- **El mismo catálogo de herramientas** para el copiloto local, Claude, Ollama y MCP: la IA decide qué hacer, el código de AstroFilm lo hace bien.
- **Quitar silencios con criterio**: no trocea la canción ni se come los planos de recurso.
- **Proyecto en JSON** pensado para git y para la IA.
- **Dónde se conecta AstroFilm**: la lista exacta de servidores que se contactan (por defecto, ninguno).
- **Versiones** del montaje sin duplicar archivos.

## Descargar

En [**Releases**](https://github.com/AstroSoftwareMoon/AstroFilm/releases/latest) hay binarios para:

| Sistema | Archivo |
| --- | --- |
| Windows (x64) | `astrofilm-…-windows-x86_64.zip` |
| macOS (Apple Silicon) | `astrofilm-…-macos-arm64.tar.gz` |
| macOS (Intel) | `astrofilm-…-macos-x86_64.tar.gz` |
| Linux (x64) | `astrofilm-…-linux-x86_64.tar.gz` |

Cada paquete trae `astrofilm` (la app) y `astrofilm-cli`, con `SHA256SUMS.txt`.

AstroFilm necesita **FFmpeg** instalado (o el ejecutable `ffmpeg` junto a `astrofilm`):

```bash
winget install ffmpeg          # Windows
brew install ffmpeg            # macOS
sudo apt install ffmpeg        # Debian/Ubuntu
```

## Línea de comandos

```bash
astrofilm-cli new viaje.astrofilm --size 1920x1080 --fps 30
astrofilm-cli import viaje.astrofilm clips/*.mp4 musica.mp3 --append
astrofilm-cli ai viaje.astrofilm "quita los silencios, corta al ritmo y look cine"
astrofilm-cli render viaje.astrofilm -o viaje.mp4
astrofilm-cli render viaje.astrofilm -o viaje-vertical.mp4 --format "Vertical 9:16"
astrofilm-cli frame viaje.astrofilm 12.5 -o fotograma.png
astrofilm-cli transcribe viaje.astrofilm 6 --url http://localhost:8080/v1
astrofilm-cli srt viaje.astrofilm -o viaje.srt
astrofilm-cli mcp viaje.astrofilm      # servidor MCP por stdio
```

## Atajos

| Tecla | Acción |
| --- | --- |
| Espacio · J K L | Reproducir/pausa · atrás 5 s · pausa · reproducir |
| ← → (Mayús) | Fotograma a fotograma (segundo a segundo) |
| S · Ctrl+B | Cortar en el cabezal |
| Supr · Mayús+Supr | Borrar · borrar cerrando el hueco |
| Ctrl+Z · Ctrl+Mayús+Z | Deshacer · rehacer |
| Ctrl+K | Paleta de comandos e IA |
| Ctrl+D · M | Duplicar · marcador |
| Ctrl+S · Ctrl+O · Ctrl+I | Guardar · abrir · importar |
| Ctrl + rueda | Zoom en la línea de tiempo |

## Compilar

Necesitas Rust 1.94 o posterior y FFmpeg. En Linux, además, las cabeceras de ALSA:

```bash
sudo apt install libasound2-dev ffmpeg      # Debian/Ubuntu
cargo build --release
./target/release/astrofilm                  # la app
./target/release/astrofilm-cli --help       # la terminal
cargo test --workspace                      # 62 pruebas
scripts/demo-media.sh demo/                 # medios de demostración
```

Sin audio en tiempo real (por ejemplo, en un servidor): `cargo build --release --no-default-features -p astrofilm`.

Cada push compila y prueba en Linux, Windows y macOS con GitHub Actions. Al
publicar una versión, el flujo **Release** genera los binarios de las cuatro
plataformas y los sube a la release con sus sumas SHA-256.

## Arquitectura

Siete crates de Rust, del núcleo a la interfaz ([detalle](docs/ARQUITECTURA.md)):

| Crate | Qué hace |
| --- | --- |
| `astrofilm-core` | Modelo de proyecto, edición no destructiva, historial, fotogramas clave, looks, subtítulos. |
| `astrofilm-render` | Compositor por CPU (rayon), color, LUT, croma, títulos, transiciones, mezcla de audio. |
| `astrofilm-analysis` | Silencios, pulsos (FFT), EBU R128, escenas, zona de interés, igualar color. |
| `astrofilm-media` | FFmpeg como proceso: sondeo, flujos de fotogramas, cachés, proxies, exportación. |
| `astrofilm-ai` | Herramientas, copiloto local, Claude, Ollama/OpenAI-compatible, Whisper, MCP. |
| `astrofilm-cli` | Todo lo anterior desde la terminal. |
| `astrofilm` | La app de escritorio (egui). |

## Privacidad

- Sin cuenta, sin telemetría, sin analíticas, sin comprobación de actualizaciones.
- Los ajustes se guardan solo en tu equipo; las claves de API se leen de variables de entorno o se usan solo durante la sesión.
- Con el copiloto local u Ollama, **nada sale de tu equipo**.
- Con un modelo remoto, solo se envía la estructura del montaje y tu petición.

## Hoja de ruta

- Aceleración por GPU (wgpu) para la vista previa en 4K.
- Edición por texto completa (borrar frases en la transcripción).
- Multicámara y sincronización por audio.
- Plantillas de títulos animados y gráficos en movimiento.
- Paquetes instalables (MSI, DMG, AppImage) con FFmpeg incluido.

## Licencia

**GPL-3.0-or-later** (ver [`LICENSE`](LICENSE)). La tipografía Outfit se
distribuye con la [SIL Open Font License](assets/fonts/OFL.txt).
