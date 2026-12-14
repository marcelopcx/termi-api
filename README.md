# Termi-API

Cliente de APIs REST para la terminal estilo Postman con proyectos separados, colecciones OpenCollection (`.yml`) y JSON, entornos `{{variables}}`, editor de body JSON e importación de cURL y Postman.

Todo corre dentro de un único binario de Rust (~2.3 MB) escrito con `ratatui` y HTTPS nativo (`ureq` + `rustls`), sin Electron ni procesos pesados. Funciona en macOS y Linux con teclado y ratón, organiza cada proyecto en su propia carpeta, carga automáticamente archivos `opencollection.yml` (Bruno / OpenCollection) y resalta las respuestas JSON con búsqueda en vivo.

| Colecciones, Params y respuesta JSON | Vista dividida y Body JSON |
|---|---|
| ![Vista principal con proyecto, parámetros y respuesta JSON resaltada](docs/img/principal.png) | ![Vista lado a lado con petición POST JSON en tema Catppuccin](docs/img/body_split.png) |
| **Selector de proyectos (`P`)** | **Atajos** |
| ![Selector multi-proyecto con conteo de endpoints](docs/img/proyectos.png) | ![Hoja de atajos en tema Tokyo Night](docs/img/atajos.png) |

## Instalación

### 1. Requisitos

- **Obligatorio**: Rust (`cargo`). No requiere ninguna otra dependencia externa.

### 2. Compilar e instalar

```bash
git clone https://github.com/marcelopcx/termi-api.git
cd termi-api
sh install.sh
```

Esto instala el binario en `~/.local/bin/termi-api`.

### 3. Abrir (y alias opcional)

```bash
termi-api                             # Abre tus proyectos y colecciones
termi-api --collection ~/mis-apis     # Usa una carpeta raíz distinta
termi-api --import-postman col.json   # Importa una colección Postman v2.1
termi-api --demo                      # Vista interactiva con APIs de ejemplo
```

Alias recomendado en `~/.zshrc` o `~/.bashrc`:

```bash
alias api='termi-api'
```

También puedes fijar la carpeta raíz con `export TERMI_API_DIR="$HOME/apis"`.

## Qué incluye

- **Separación real por proyectos (`P` y `[` / `]`)**: cada carpeta de primer nivel es un proyecto independiente con sus propias subcarpetas colapsables (`c` o clic en `▾`), sus endpoints y su propio entorno `opencollection.yml`.
- **Compatible con OpenCollection / Bruno (`.yml`) y JSON**: lee y guarda colecciones `.yml` sin destruir tus scripts de prueba ni tu estructura de carpetas, e importa colecciones **Postman v2.1** (`--import-postman`) y comandos **`cURL`** (`I`).
- **Constructor completo de peticiones (`1`–`4`)**: `Params` y `Headers` con casillas `☑`/`☐` y edición directa con `Enter`, `Auth` (`Bearer`, `Basic`, `API Key`) y `Body` (`JSON`, `Texto`, `Form`) con editor multilínea integrado (`i`), formateador JSON (`Ctrl+B`) y salto a `$EDITOR` (`Ctrl+E`).
- **Entornos y `{{variables}}` (`e`)**: cambia de entorno al vuelo, edita cualquier variable con `Enter`, crea o elimina variables y entornos, con resaltado visual de `{{variable}}` en la URL.
- **Respuestas rápidas y legibles (`5`–`7`)**: peticiones HTTP/HTTPS asíncronas con estado por color, latencia en ms y tamaño; resaltado de sintaxis JSON con búsqueda (`/`), tabla de headers, generador de **`cURL`** listo para copiar (`Ctrl+K`) y copiado de respuesta (`Ctrl+Y` o clic derecho).
- **Vista flexible y temas**: alterna entre vista horizontal y lado a lado (`v`), oculta la barra lateral (`Ctrl+L`) y cambia entre 5 temas truecolor (`F2`).

## Atajos

Todo funciona también con el ratón (clic en proyecto, entorno, método, URL, botón Enviar, pestañas y carpetas colapsables). Pulsa **`?`** dentro de la app para abrir la hoja de atajos.

### Proyectos, entornos y navegación

| Tecla | Acción |
|---|---|
| `P` o `[` / `]` | Abrir selector de **Proyectos** (`n` crea uno nuevo) / Cambiar rápido |
| `e` | Abrir **Entornos y `{{variables}}`** (`Enter` edita, `a` añade, `n` nuevo entorno) |
| `Tab` / `Shift+Tab` | Alternar foco entre Colecciones, Petición y Respuesta |
| `c` (en lista) | Colapsar o expandir la carpeta actual |
| `H` / `v` / `Ctrl+L` | Historial de envíos / Alternar split / Ocultar barra lateral |
| `F2` / `?` / `q` | Cambiar tema (5 temas) / Ayuda / Salir |

### Peticiones y envío

| Tecla | Acción |
|---|---|
| `s` / `F5` / `Ctrl+Enter` | Enviar la petición HTTP actual |
| `m` / `u` | Cambiar método HTTP / Editar URL con `{{variables}}` |
| `1` / `2` / `3` / `4` | Pestañas de Petición: Params, Headers, Auth, Body |
| `5` / `6` / `7` | Pestañas de Respuesta: Cuerpo, Headers, cURL |
| `Enter` / `a` / `Espacio` / `d` | Editar / Añadir / Activar / Eliminar en Params, Headers o Auth |
| `i` / `Ctrl+B` / `Ctrl+E` | Editor Body JSON / Formatear JSON / Abrir Body en `$EDITOR` |
| `n` / `r` / `D` / `d` | Nueva petición / Renombrar / Duplicar / Papelera |
| `I` / `Ctrl+K` / `Ctrl+Y` | Importar cURL / Copiar como cURL / Copiar respuesta |
| `/` o `Ctrl+F` | Buscar dentro de la respuesta |

## Cómo funciona

![Arquitectura de Termi-API](docs/diagramas/arquitectura.svg)

`termi-api` lee tus carpetas de proyectos directamente desde disco (soportando tanto archivos `.yml` de OpenCollection como `.json`), interpola las `{{variables}}` del entorno activo y ejecuta las peticiones HTTP/HTTPS en un hilo secundario usando `ureq` y `rustls` para mantener la interfaz siempre fluida.

- **Preferencias y entornos guardados**: `~/.config/termi-api/config.json`

## Estructura del código

```text
src/
  main.rs     arranque, CLI (--collection, --import-postman, --demo) y handoff a $EDITOR
  app.rs      estado multi-proyecto, worker HTTP asíncrono, editor Body y modales
  ui.rs       interfaz de 3 paneles, vista split, selector de proyectos y 5 temas
  cliente.rs  motor HTTP (ureq/rustls), interpolación {{vars}}, JSON, cURL y Postman
  almacen.rs  carga y guardado de proyectos OpenCollection (.yml) y JSON
  estado.rs   preferencias persistentes, entornos y portapapeles
  tipos.rs    modelos de datos, paletas truecolor y utilidades
docs/         diagrama de arquitectura y capturas
install.sh    compila en release e instala en ~/.local/bin/termi-api
```

## Licencia

[GNU AGPL v3](LICENSE). Puedes usarlo, modificarlo y compartirlo libremente; si distribuyes una versión modificada o la ofreces como servicio en red, debes publicar también tus cambios bajo la misma licencia.
