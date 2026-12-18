# Investigación: qué les falta a los editores de vídeo

Antes de escribir una línea de AstroFilm repasamos los editores más usados en
2026 para ver qué hacen bien, qué les falta y qué piden quienes los usan. Este
documento resume esa investigación y explica cómo responde AstroFilm a cada
problema.

> Las reseñas «de los mejores editores» que circulan suelen estar escritas por
> empresas que venden otro editor. Hemos dado más peso a la documentación
> oficial, a los foros de cada proyecto y a los wikis de distribuciones (Arch,
> NixOS) que a las listas comerciales.

## Los editores, uno a uno

| Editor | Lo mejor | Lo que falla o falta |
| --- | --- | --- |
| **DaVinci Resolve** | Corrección de color de referencia; versión gratuita muy completa. | Exige una GPU potente con CUDA u OpenCL; en Linux la versión gratuita no admite bien H.264/H.265 ni AAC por licencias, y la gráfica integrada no está soportada. Lo avanzado (Studio) es de pago. |
| **Adobe Premiere Pro** | Estándar de la industria, ecosistema enorme. | Solo por suscripción; sin versión para Linux; las funciones de IA dependen de la nube de Adobe. |
| **Final Cut Pro** | Muy rápido en Mac, línea de tiempo magnética. | Solo macOS; interfaz muy particular para quien viene de otros editores. |
| **CapCut** | Facilísimo, plantillas y efectos para redes. | Polémica por sus condiciones de uso (licencia amplia sobre lo que se sube a su nube), funciones de IA (subtítulos automáticos, quitar fondo) que pasaron a ser de pago y disponibilidad inestable en EE. UU. |
| **Descript** | Edición por texto: borras palabras de la transcripción y se borran del vídeo. | Depende de la nube; lento con archivos grandes según varias reseñas; precisión irregular de algunas herramientas de IA. |
| **Kdenlive** | Libre, potente, multiplataforma. | Errores abiertos de estabilidad y de visualización de clips; curva de aprendizaje alta. |
| **Shotcut** | Libre, admite muchísimos formatos. | Interfaz recargada; fallos recientes con complementos de audio. |
| **OpenShot** | El más sencillo para empezar. | Techo bajo: se queda corto en proyectos exigentes. |
| **Olive** | Arquitectura moderna. | Sigue en alfa/beta y le faltan funciones avanzadas. |

## Problemas que se repiten

1. **La IA vive en la nube y se cobra aparte.** Subtítulos automáticos, quitar
   silencios o reencuadrar para vertical suelen ser de pago y obligan a subir
   tus vídeos a servidores ajenos.
2. **Privacidad y propiedad.** Las condiciones de algunos editores dan
   licencias muy amplias sobre lo que subes.
3. **Hardware y plataforma.** Resolve pide una GPU dedicada; Final Cut solo
   funciona en Mac; Premiere no existe en Linux; los códecs en Linux cojean.
4. **Formatos cerrados.** Los proyectos son binarios opacos: no se pueden
   versionar con git, revisar en un *pull request* ni generar con un script.
5. **Cero automatización.** Casi ninguno se puede manejar desde la terminal, un
   servidor o una IA externa.
6. **Un vídeo, muchas pantallas.** Publicar en YouTube (16:9), TikTok/Reels
   (9:16) e Instagram (1:1 y 4:5) obliga a rehacer o duplicar el montaje.
7. **Sonido descuidado.** Pocos miden la sonoridad (LUFS) o bajan la música
   bajo la voz automáticamente sin pagar extras.
8. **Probar ideas da miedo.** Para comparar dos montajes hay que duplicar el
   proyecto entero.
9. **Los libres se cuelgan.** La estabilidad es la queja número uno de los
   editores de código abierto.

## Cómo responde AstroFilm

| Problema | Respuesta de AstroFilm |
| --- | --- |
| IA en la nube y de pago | **Copiloto local** que entiende órdenes sin conexión, y análisis local (silencios, ritmo, escenas, reencuadre, sonoridad, color). La IA generativa es opcional: Ollama en tu PC, Claude o cualquier servidor compatible con OpenAI. |
| Privacidad | Sin cuenta ni telemetría. Panel **«Dónde se conecta AstroFilm»**. A un modelo solo se le envía la *estructura* del montaje (nombres y tiempos), nunca imágenes ni audio. |
| Hardware y plataforma | **Rust** + compositor por CPU en paralelo: funciona sin GPU dedicada en Windows, macOS y Linux. FFmpeg como proceso externo: los códecs de tu FFmpeg, sin licencias raras. |
| Formatos cerrados | Proyecto `.astrofilm` en **JSON legible**, pensado para git y para que una IA lo entienda. |
| Cero automatización | **`astrofilm-cli`** (render, IA, transcripción, SRT) y **servidor MCP** para que Claude Desktop, Claude Code u otro agente editen tus proyectos. |
| Muchas pantallas | **«Una edición, todas las pantallas»**: exporta 16:9, 9:16, 1:1 y 4:5 a la vez, con reencuadre que sigue la acción. |
| Sonido | Sonoridad **EBU R128 / BS.1770** real, **ducking** automático y limitador. |
| Probar ideas | **Versiones** del montaje dentro del mismo proyecto, y deshacer de un golpe cada petición a la IA. |
| Estabilidad | Rust (sin fallos de memoria), núcleo sin dependencias de interfaz y **62 pruebas automáticas**, incluidas pruebas de extremo a extremo con FFmpeg real. |

## Fuentes

- TechRadar — [Best video editing software](https://www.techradar.com/best/best-video-editing-software)
- Videomaker — [The best video editing software 2026](https://www.videomaker.com/buyers-guide/best-video-editing-software/)
- Digital Camera World — [The best video editing software in 2026](https://www.digitalcameraworld.com/uk/buying-guides/best-video-editing-software)
- Digital Camera World — [CapCut's new terms of service are angering the internet](https://www.digitalcameraworld.com/tech/social-media/capcuts-new-terms-of-service-are-angering-the-internet-and-so-confusing-that-video-editors-are-asking-chatgpt-to-decipher-them)
- TechRadar Pro — [CapCut changes to its T&C](https://www.techradar.com/pro/popular-video-editing-app-capcut-wants-to-use-any-content-you-produce-for-free-forever-heres-what-you-should-know)
- TechSmith — [CapCut alternatives 2026](https://www.techsmith.com/blog/capcut-alternative/)
- Ramp — [CapCut vs. Descript](https://ramp.com/vendors/capcut/alternatives/capcut-vs-descript)
- NixOS Wiki — [DaVinci Resolve](https://wiki.nixos.org/wiki/DaVinci_Resolve)
- ArchWiki — [DaVinci Resolve](https://wiki.archlinux.org/title/DaVinci_Resolve)
- Foro de Blackmagic — [h264 support in Resolve on Linux?](https://forum.blackmagicdesign.com/viewtopic.php?p=431317)
- KDE Discuss — [Etiqueta kdenlive](https://discuss.kde.org/tag/kdenlive)
- Foro de Shotcut — [Bugs](https://forum.shotcut.org/c/bug/6)
- Flixier — [Video editing software for Linux](https://flixier.com/blog/video-editing-software-for-linux)
- Movavi — [Open source video editors tested in 2026](https://www.movavi.com/learning-portal/open-source-video-editor.html)

*Investigación hecha en diciembre de 2026. Precios y condiciones cambian: comprueba siempre la fuente.*
