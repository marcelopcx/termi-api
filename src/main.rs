mod almacen;
mod app;
mod cliente;
mod estado;
mod tipos;
mod ui;

use crate::almacen::guardar_peticion;
use crate::app::App;
use crate::cliente::importar_postman_json;
use crate::tipos::{coleccion_dir_defecto, TipoBody};
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::Terminal;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut dir: Option<PathBuf> = None;
    let mut es_demo = false;
    let mut import_postman: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                println!(
                    "termi-api {} — Cliente de APIs REST para la terminal estilo Postman\n\n\
                     Uso:\n  \
                     termi-api                             Abre tus colecciones (~/apis)\n  \
                     termi-api --collection <carpeta>      Usa una carpeta de colección específica\n  \
                     termi-api --import-postman <archivo>  Importa una colección Postman v2.1\n  \
                     termi-api --demo                      Vista interactiva con APIs de ejemplo",
                    env!("CARGO_PKG_VERSION")
                );
                return Ok(());
            }
            "-v" | "--version" => {
                println!("termi-api {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "--demo" => es_demo = true,
            "--collection" | "--dir" if i + 1 < args.len() => {
                i += 1;
                dir = Some(PathBuf::from(&args[i]));
            }
            "--import-postman" if i + 1 < args.len() => {
                i += 1;
                import_postman = Some(PathBuf::from(&args[i]));
            }
            _ => {}
        }
        i += 1;
    }

    let raiz = dir.unwrap_or_else(coleccion_dir_defecto);

    if let Some(archivo) = import_postman {
        match fs::read_to_string(&archivo)
            .map_err(|e| format!("No se pudo leer {}: {e}", archivo.display()))
            .and_then(|txt| importar_postman_json(&txt))
        {
            Ok(lista) => {
                let mut ok = 0usize;
                for p in &lista {
                    if guardar_peticion(&raiz, p).is_ok() {
                        ok += 1;
                    }
                }
                println!("✔ {ok} peticiones importadas en {}", raiz.display());
            }
            Err(e) => {
                eprintln!("Error: {e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }

    let mut app = App::nuevo(raiz, es_demo);

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let res = ejecutar_bucle(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen, DisableMouseCapture)?;
    terminal.show_cursor()?;
    res
}

fn ejecutar_bucle(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> io::Result<()> {
    while !app.salir {
        app.tick_update();
        terminal.draw(|f| ui::dibujar(f, app))?;

        if app.abrir_body_editor {
            app.abrir_body_editor = false;
            editar_body_en_editor(terminal, app)?;
            continue;
        }

        if event::poll(Duration::from_millis(33))? {
            match event::read()? {
                Event::Key(k) => app.manejar_tecla(k),
                Event::Mouse(m) => app.manejar_raton(m),
                _ => {}
            }
        }
    }
    Ok(())
}

fn editar_body_en_editor(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> io::Result<()> {
    let Some(pet) = app.peticion_actual().cloned() else {
        return Ok(());
    };
    let tmp = std::env::temp_dir().join(format!("termi-api-body-{}.json", pet.id));
    let _ = fs::write(&tmp, &pet.body);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen, DisableMouseCapture)?;
    terminal.show_cursor()?;

    let editor = std::env::var("VISUAL")
        .or_else(|_| std::env::var("EDITOR"))
        .unwrap_or_else(|_| "vi".into());
    let _ = Command::new(&editor).arg(&tmp).status();

    enable_raw_mode()?;
    execute!(terminal.backend_mut(), EnterAlternateScreen, EnableMouseCapture)?;
    terminal.clear()?;

    if let Ok(nuevo) = fs::read_to_string(&tmp) {
        let _ = fs::remove_file(&tmp);
        if let Some(p) = app.peticion_actual_mut() {
            p.body = nuevo;
            if p.body_tipo == TipoBody::Ninguno && !p.body.trim().is_empty() {
                p.body_tipo = TipoBody::Json;
            }
        }
        app.sincronizar_actual();
        app.persistir_actual();
        app.toast("Body actualizado desde $EDITOR");
    }
    Ok(())
}
