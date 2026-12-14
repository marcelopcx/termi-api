use crate::app::{App, HitRect};
use crate::cliente::{generar_curl, resaltar_json};
use crate::tipos::{
    formato_tamano, AuthConfig, Modo, Paleta, PanelFoco, ParKV, TabPeticion, TabRespuesta,
};
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};
use ratatui::Frame;
use unicode_width::UnicodeWidthStr;

pub fn dibujar(f: &mut Frame, app: &mut App) {
    let p = app.config.tema.paleta();
    let area = f.area();
    f.render_widget(Block::default().style(Style::default().bg(p.canvas).fg(p.texto)), area);

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // Top bar
            Constraint::Min(10),   // Cuerpo
            Constraint::Length(1), // Barra inferior
        ])
        .split(area);

    dibujar_top_bar(f, app, root[0], &p);
    dibujar_cuerpo(f, app, root[1], &p);
    dibujar_barra_inferior(f, app, root[2], &p);

    match app.modo {
        Modo::ModalNuevaPeticion => dibujar_modal_doble(
            f,
            " Nueva petición ",
            "Nombre de la petición:",
            &app.input_a,
            "Colección:",
            &app.input_b,
            app.campo_modal,
            area,
            &p,
        ),
        Modo::ModalRenombrar => dibujar_modal_simple(
            f,
            " Renombrar petición ",
            "Nuevo nombre:",
            &app.input_a,
            area,
            &p,
        ),
        Modo::ModalNuevoKV => {
            let accion = if app.editando_indice.is_some() {
                "Editar"
            } else {
                "Añadir"
            };
            let tit = if app.tab_req == TabPeticion::Params {
                format!(" {accion} Query Param ")
            } else {
                format!(" {accion} Header HTTP ")
            };
            dibujar_modal_doble(
                f,
                &tit,
                "Clave:",
                &app.input_a,
                "Valor (soporta {{variable}} · ^U limpiar):",
                &app.input_b,
                app.campo_modal,
                area,
                &p,
            );
        }
        Modo::ModalAuth => {
            let (l1, l2) = match app.peticion_actual().map(|x| &x.auth) {
                Some(AuthConfig::Bearer { .. }) => ("Bearer Token (soporta {{token}}):", ""),
                Some(AuthConfig::Basic { .. }) => ("Usuario:", "Contraseña:"),
                _ => ("Nombre del header (ej. X-API-Key):", "Valor:"),
            };
            if l2.is_empty() {
                dibujar_modal_simple(f, " Autenticación Bearer ", l1, &app.input_a, area, &p);
            } else {
                dibujar_modal_doble(
                    f,
                    " Configurar Autenticación ",
                    l1,
                    &app.input_a,
                    l2,
                    &app.input_b,
                    app.campo_modal,
                    area,
                    &p,
                );
            }
        }
        Modo::ModalEntornos => dibujar_modal_entornos(f, app, area, &p),
        Modo::ModalEditarVar => {
            let tit = if app.editando_indice.is_some() {
                " Editar {{variable}} "
            } else {
                " Nueva {{variable}} "
            };
            dibujar_modal_doble(
                f,
                tit,
                "Nombre (sin llaves, ej. base_url):",
                &app.input_a,
                "Valor (^U para limpiar):",
                &app.input_b,
                app.campo_modal,
                area,
                &p,
            );
        }
        Modo::ModalNuevoEntorno => dibujar_modal_simple(
            f,
            " Nuevo entorno ",
            "Nombre del entorno (ej. Local, Staging, Producción):",
            &app.input_a,
            area,
            &p,
        ),
        Modo::ModalProyectos => dibujar_modal_proyectos(f, app, area, &p),
        Modo::ModalNuevoProyecto => dibujar_modal_simple(
            f,
            " Nuevo proyecto ",
            "Nombre del proyecto (creará su carpeta y opencollection.yml):",
            &app.input_a,
            area,
            &p,
        ),
        Modo::ModalImportCurl => dibujar_modal_simple(
            f,
            " Importar comando cURL ",
            "Pega un comando curl completo (ej. curl -X POST https://...):",
            &app.input_a,
            area,
            &p,
        ),
        Modo::Ayuda => dibujar_modal_ayuda(f, area, &p),
        _ => {}
    }
}

fn dibujar_top_bar(f: &mut Frame, app: &mut App, area: Rect, p: &Paleta) {
    let st = Style::default().bg(p.panel).fg(p.texto);
    f.render_widget(Block::default().style(st), area);

    let proy_nom = app.proyecto_actual().to_string();
    let env_nom = app
        .entorno_actual()
        .map(|e| e.nombre.as_str())
        .unwrap_or("Sin entorno")
        .to_string();

    let proy_lbl = format!(" ◆ {} [P] ", recortar(&proy_nom, 22));
    let env_lbl = format!(" ⚙ {} [e] ", recortar(&env_nom, 20));

    let izq_base_w = 14u16; // " ◈ TERMI-API  "
    let proy_w = proy_lbl.width() as u16;
    let env_w = env_lbl.width() as u16;

    app.hit_proyecto = Rect::new(area.x + izq_base_w, area.y, proy_w, 1);
    app.hit_entorno = Rect::new(area.x + izq_base_w + proy_w + 1, area.y, env_w, 1);

    let izq = vec![
        Span::styled(" ◈ ", Style::default().fg(p.acento).bg(p.panel)),
        Span::styled(
            "TERMI-API",
            Style::default()
                .fg(p.texto)
                .bg(p.panel)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("  ", st),
        Span::styled(
            proy_lbl,
            Style::default()
                .fg(p.acento_oscuro)
                .bg(p.azul)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" ", st),
        Span::styled(
            env_lbl,
            Style::default()
                .fg(p.acento_oscuro)
                .bg(p.acento)
                .add_modifier(Modifier::BOLD),
        ),
    ];

    let centro = if app.enviando {
        let frames = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
        let sp = frames[(app.tick / 2) % frames.len()];
        vec![Span::styled(
            format!(" {sp} Enviando petición... "),
            Style::default()
                .fg(p.aviso)
                .bg(p.panel)
                .add_modifier(Modifier::BOLD),
        )]
    } else if let Some((msg, _)) = &app.toast {
        vec![Span::styled(
            format!(" {msg} "),
            Style::default()
                .fg(p.exito)
                .bg(p.panel)
                .add_modifier(Modifier::BOLD),
        )]
    } else {
        Vec::new()
    };

    let mut der = vec![Span::styled(
        format!("{} ", app.config.tema.nombre()),
        Style::default().fg(p.tenue).bg(p.panel),
    )];
    if app.es_demo {
        der.push(Span::styled(
            " Demo ",
            Style::default()
                .fg(p.aviso)
                .bg(p.panel)
                .add_modifier(Modifier::BOLD),
        ));
    }

    let izq_w = (izq_base_w + proy_w + 1 + env_w + 1).min(area.width.saturating_sub(24));
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(izq_w),
            Constraint::Min(10),
            Constraint::Length(22),
        ])
        .split(area);

    f.render_widget(Paragraph::new(Line::from(izq)).style(st), cols[0]);
    f.render_widget(
        Paragraph::new(Line::from(centro))
            .alignment(Alignment::Center)
            .style(st),
        cols[1],
    );
    f.render_widget(
        Paragraph::new(Line::from(der))
            .alignment(Alignment::Right)
            .style(st),
        cols[2],
    );
}

fn dibujar_cuerpo(f: &mut Frame, app: &mut App, area: Rect, p: &Paleta) {
    let derecha = if app.config.mostrar_sidebar && area.width >= 96 {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(29), Constraint::Min(60)])
            .split(area);
        dibujar_sidebar(f, app, cols[0], p);
        cols[1]
    } else {
        app.area_sidebar = Rect::default();
        app.hits_sidebar.clear();
        area
    };

    let v_parts = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(10)])
        .split(derecha);

    dibujar_barra_url(f, app, v_parts[0], p);

    if app.config.split_horizontal || v_parts[1].width < 92 {
        let split = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(44), Constraint::Percentage(56)])
            .split(v_parts[1]);
        dibujar_peticion(f, app, split[0], p);
        dibujar_respuesta(f, app, split[1], p);
    } else {
        let split = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(46), Constraint::Percentage(54)])
            .split(v_parts[1]);
        dibujar_peticion(f, app, split[0], p);
        dibujar_respuesta(f, app, split[1], p);
    }
}

fn dibujar_sidebar(f: &mut Frame, app: &mut App, area: Rect, p: &Paleta) {
    app.area_sidebar = area;
    app.hits_sidebar.clear();
    app.hits_carpetas.clear();
    let enf = app.foco == PanelFoco::Colecciones;

    let proy_act = app.proyecto_actual().to_string();
    let ids_proy = app.peticiones_del_proyecto();
    let titulo = if app.mostrar_historial {
        " Historial [H] ".to_string()
    } else {
        format!(" ◆ {} ({}) ", recortar(&proy_act, 17), ids_proy.len())
    };
    let bloque = Block::default()
        .title(titulo)
        .title_style(
            Style::default()
                .fg(if enf { p.acento } else { p.tenue })
                .add_modifier(Modifier::BOLD),
        )
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(if enf { p.borde_activo } else { p.borde }))
        .style(Style::default().bg(p.sidebar).fg(p.texto));
    let inner = bloque.inner(area);
    f.render_widget(bloque, area);

    let mut y = inner.y;
    let max_y = inner.y + inner.height;
    let w = inner.width as usize;

    if app.mostrar_historial {
        if app.historial.is_empty() {
            f.render_widget(
                Paragraph::new(Span::styled(
                    "  Sin envíos recientes",
                    Style::default().fg(p.tenue),
                )),
                Rect::new(inner.x, y + 1, inner.width, 1),
            );
            return;
        }
        for h in &app.historial {
            if y + 1 >= max_y {
                break;
            }
            let st_col = color_status(h.status, p);
            let l1 = Line::from(vec![
                Span::styled(
                    format!(" {:<4} ", h.metodo.corto()),
                    Style::default()
                        .fg(h.metodo.color(p))
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{} ", h.status),
                    Style::default().fg(st_col).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{}ms · {}", h.duracion_ms, h.hora),
                    Style::default().fg(p.tenue),
                ),
            ]);
            let l2 = Line::from(Span::styled(
                format!(" {}", recortar(&h.url, w.saturating_sub(2))),
                Style::default().fg(p.texto),
            ));
            f.render_widget(Paragraph::new(vec![l1, l2]), Rect::new(inner.x, y, inner.width, 2));
            y += 2;
        }
        return;
    }

    enum FilaSide {
        Vacio,
        Cab(String, bool, usize),
        Item(usize),
    }
    let mut filas: Vec<FilaSide> = Vec::new();
    let mut col_actual = String::new();
    let mut fila_sel = 0usize;

    for &idx in &ids_proy {
        let pet = &app.peticiones[idx];
        let clave_carp = format!("{proy_act}::{}", pet.coleccion);
        let colapsada = app.carpetas_colapsadas.contains(&clave_carp);
        if pet.coleccion != col_actual {
            if !col_actual.is_empty() {
                filas.push(FilaSide::Vacio);
            }
            col_actual = pet.coleccion.clone();
            let cnt = ids_proy
                .iter()
                .filter(|&&j| app.peticiones[j].coleccion == col_actual)
                .count();
            filas.push(FilaSide::Cab(col_actual.clone(), colapsada, cnt));
        }
        if !colapsada {
            if idx == app.sel_peticion {
                fila_sel = filas.len();
            }
            filas.push(FilaSide::Item(idx));
        }
    }

    let alto = inner.height as usize;
    let offset = if fila_sel + 2 > alto {
        (fila_sel + 2 - alto).min(filas.len().saturating_sub(alto))
    } else {
        0
    };

    for fila in filas.into_iter().skip(offset).take(alto) {
        if y >= max_y {
            break;
        }
        match fila {
            FilaSide::Vacio => {}
            FilaSide::Cab(c, colapsada, cnt) => {
                let rect = Rect::new(inner.x, y, inner.width, 1);
                app.hits_carpetas
                    .push((rect, format!("{proy_act}::{c}")));
                let ico = if colapsada { "▸" } else { "▾" };
                let cnt_s = format!("{cnt} ");
                let nom_c = recortar(&c, w.saturating_sub(4 + cnt_s.width()));
                let pad = w.saturating_sub(3 + nom_c.width() + cnt_s.width());
                f.render_widget(
                    Paragraph::new(Line::from(vec![
                        Span::styled(
                            format!(" {ico} "),
                            Style::default().fg(p.acento).add_modifier(Modifier::BOLD),
                        ),
                        Span::styled(
                            nom_c,
                            Style::default().fg(p.tenue).add_modifier(Modifier::BOLD),
                        ),
                        Span::raw(" ".repeat(pad)),
                        Span::styled(cnt_s, Style::default().fg(p.borde)),
                    ])),
                    rect,
                );
            }
            FilaSide::Item(idx) => {
                let pet = &app.peticiones[idx];
                let sel = idx == app.sel_peticion;
                let bg = if sel { p.sel } else { p.sidebar };
                let rect = Rect::new(inner.x, y, inner.width, 1);
                app.hits_sidebar.push(HitRect { rect, id: idx });

                let badge = format!("{:<4}", pet.metodo.corto());
                let nom = recortar(&pet.nombre, w.saturating_sub(8));
                let pad = w.saturating_sub(7 + nom.width());
                let linea = Line::from(vec![
                    Span::styled(
                        if sel { "▌" } else { " " },
                        Style::default().fg(p.acento).bg(bg),
                    ),
                    Span::styled(
                        format!(" {badge} "),
                        Style::default()
                            .fg(pet.metodo.color(p))
                            .bg(bg)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        nom,
                        Style::default()
                            .fg(if sel { p.texto } else { p.tenue })
                            .bg(bg)
                            .add_modifier(if sel { Modifier::BOLD } else { Modifier::empty() }),
                    ),
                    Span::styled(" ".repeat(pad), Style::default().bg(bg)),
                ]);
                f.render_widget(Paragraph::new(linea), rect);
            }
        }
        y += 1;
    }
}

fn dibujar_barra_url(f: &mut Frame, app: &mut App, area: Rect, p: &Paleta) {
    let editando = app.modo == Modo::EditarUrl;
    let bloque = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(if editando { p.acento } else { p.borde }))
        .style(Style::default().bg(p.panel).fg(p.texto));
    let inner = bloque.inner(area);
    f.render_widget(bloque, area);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(10),
            Constraint::Min(20),
            Constraint::Length(16),
        ])
        .split(inner);

    app.hit_metodo = cols[0];
    app.hit_url = cols[1];
    app.hit_enviar = cols[2];

    let metodo = app
        .peticion_actual()
        .map(|x| x.metodo)
        .unwrap_or(crate::tipos::Metodo::Get);
    let m_col = metodo.color(p);
    f.render_widget(
        Paragraph::new(Span::styled(
            format!(" {:^6} ▾", metodo.as_str()),
            Style::default()
                .fg(p.acento_oscuro)
                .bg(m_col)
                .add_modifier(Modifier::BOLD),
        )),
        cols[0],
    );

    let url_txt = if editando {
        format!(" {}▍", app.url_buf)
    } else {
        format!(
            " {}",
            app.peticion_actual().map(|x| x.url.as_str()).unwrap_or("")
        )
    };
    let mut url_spans = Vec::new();
    for parte in partir_variables(&url_txt) {
        let es_var = parte.starts_with("{{") && parte.ends_with("}}");
        url_spans.push(Span::styled(
            parte,
            Style::default()
                .fg(if es_var { p.acento } else { p.texto })
                .bg(p.panel)
                .add_modifier(if es_var || editando {
                    Modifier::BOLD
                } else {
                    Modifier::empty()
                }),
        ));
    }
    f.render_widget(Paragraph::new(Line::from(url_spans)), cols[1]);

    let btn_txt = if app.enviando {
        " ◌ Enviando... "
    } else {
        " ▶ Enviar [s] "
    };
    f.render_widget(
        Paragraph::new(Span::styled(
            btn_txt,
            Style::default()
                .fg(p.acento_oscuro)
                .bg(if app.enviando { p.aviso } else { p.exito })
                .add_modifier(Modifier::BOLD),
        ))
        .alignment(Alignment::Right),
        cols[2],
    );
}

fn dibujar_peticion(f: &mut Frame, app: &mut App, area: Rect, p: &Paleta) {
    app.area_peticion = area;
    app.hits_tab_req.clear();
    let enf = app.foco == PanelFoco::Peticion || app.modo == Modo::EditarBody;

    let titulo = if app.modo == Modo::EditarBody {
        " Editor Body · ^B Formatear · ^S Guardar · Esc Listo ".to_string()
    } else if app.tab_req == TabPeticion::Body {
        let bt = app
            .peticion_actual()
            .map(|x| x.body_tipo.nombre())
            .unwrap_or("Ninguno");
        format!(" Petición · Body: {bt} [t] ")
    } else {
        " Petición ".to_string()
    };
    let bloque = Block::default()
        .title(titulo)
        .title_style(
            Style::default()
                .fg(if app.modo == Modo::EditarBody {
                    p.exito
                } else if enf {
                    p.acento
                } else {
                    p.tenue
                })
                .add_modifier(Modifier::BOLD),
        )
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(if app.modo == Modo::EditarBody {
            p.exito
        } else if enf {
            p.borde_activo
        } else {
            p.borde
        }))
        .style(Style::default().bg(p.canvas).fg(p.texto));
    let inner = bloque.inner(area);
    f.render_widget(bloque, area);

    let partes = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1), Constraint::Min(3)])
        .split(inner);

    let Some(pet) = app.peticion_actual().cloned() else {
        return;
    };

    let tabs = [
        (TabPeticion::Params, format!(" 1 Params({}) ", pet.params.len())),
        (TabPeticion::Headers, format!(" 2 Headers({}) ", pet.headers.len())),
        (TabPeticion::Auth, " 3 Auth ".into()),
        (TabPeticion::Body, " 4 Body ".into()),
    ];
    let mut tab_sp = vec![Span::raw(" ")];
    let mut tx = partes[0].x + 1;
    for (tab, lbl) in tabs {
        let act = app.tab_req == tab;
        let w_lbl = lbl.width() as u16;
        app.hits_tab_req
            .push((Rect::new(tx, partes[0].y, w_lbl, 1), tab));
        tx += w_lbl + 1;
        tab_sp.push(Span::styled(
            lbl,
            if act {
                Style::default()
                    .fg(p.acento_oscuro)
                    .bg(p.acento)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(p.tenue).bg(p.panel)
            },
        ));
        tab_sp.push(Span::raw(" "));
    }
    f.render_widget(Paragraph::new(Line::from(tab_sp)), partes[0]);
    f.render_widget(
        Paragraph::new(Span::styled(
            "─".repeat(partes[1].width as usize),
            Style::default().fg(p.borde),
        )),
        partes[1],
    );

    match app.tab_req {
        TabPeticion::Params => dibujar_tabla_kv(f, &pet.params, app.sel_kv, enf, partes[2], p, "Sin query params · pulsa [a] para añadir"),
        TabPeticion::Headers => dibujar_tabla_kv(f, &pet.headers, app.sel_kv, enf, partes[2], p, "Sin headers · pulsa [a] para añadir"),
        TabPeticion::Auth => dibujar_panel_auth(f, &pet.auth, partes[2], p),
        TabPeticion::Body => dibujar_panel_body(f, app, &pet, partes[2], p),
    }
}

fn dibujar_tabla_kv(
    f: &mut Frame,
    lista: &[ParKV],
    sel: usize,
    enf: bool,
    area: Rect,
    p: &Paleta,
    vacio: &str,
) {
    if lista.is_empty() {
        f.render_widget(
            Paragraph::new(vec![
                Line::from(""),
                Line::from(Span::styled(format!("  {vacio}"), Style::default().fg(p.tenue))),
            ]),
            area,
        );
        return;
    }
    let col_k = ((area.width as usize).saturating_sub(8) * 35 / 100).clamp(14, 34);
    let col_v = (area.width as usize).saturating_sub(col_k + 9);
    let mut lineas = vec![Line::from(vec![
        Span::styled("     ", Style::default().fg(p.tenue)),
        Span::styled(
            format!("{:<w$}", "CLAVE", w = col_k),
            Style::default().fg(p.tenue).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" │ ", Style::default().fg(p.borde)),
        Span::styled(
            "VALOR",
            Style::default().fg(p.tenue).add_modifier(Modifier::BOLD),
        ),
    ])];

    for (i, kv) in lista.iter().enumerate() {
        let es_sel = enf && i == sel;
        let bg = if es_sel { p.sel } else { p.canvas };
        let chk = if kv.activo { "☑" } else { "☐" };
        let fg_chk = if kv.activo { p.exito } else { p.tenue };
        let fg_txt = if kv.activo { p.texto } else { p.tenue };
        let k_s = recortar(&kv.clave, col_k);
        let v_s = recortar(&kv.valor, col_v);
        let pad_k = col_k.saturating_sub(k_s.width());
        let pad_v = col_v.saturating_sub(v_s.width());

        lineas.push(Line::from(vec![
            Span::styled(if es_sel { " ▸ " } else { "   " }, Style::default().fg(p.acento).bg(bg)),
            Span::styled(format!("{chk} "), Style::default().fg(fg_chk).bg(bg)),
            Span::styled(k_s, Style::default().fg(p.azul).bg(bg)),
            Span::styled(" ".repeat(pad_k), Style::default().bg(bg)),
            Span::styled(" │ ", Style::default().fg(p.borde).bg(bg)),
            Span::styled(v_s, Style::default().fg(fg_txt).bg(bg)),
            Span::styled(" ".repeat(pad_v), Style::default().bg(bg)),
        ]));
    }
    lineas.push(Line::from(""));
    lineas.push(Line::from(Span::styled(
        "  [⏎] Editar  ·  [a] Añadir  ·  [Espacio] Activar/Desactivar  ·  [d] Eliminar",
        Style::default().fg(p.tenue),
    )));
    f.render_widget(Paragraph::new(lineas), area);
}

fn dibujar_panel_auth(f: &mut Frame, auth: &AuthConfig, area: Rect, p: &Paleta) {
    let mut lineas = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  Tipo actual: ", Style::default().fg(p.tenue)),
            Span::styled(
                format!(" {} ", auth.etiqueta()),
                Style::default()
                    .fg(p.acento_oscuro)
                    .bg(p.azul)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
    ];
    match auth {
        AuthConfig::Ninguna => {
            lineas.push(Line::from(Span::styled(
                "  No se enviará cabecera Authorization.",
                Style::default().fg(p.tenue),
            )));
        }
        AuthConfig::Bearer { token } => {
            lineas.push(Line::from(vec![
                Span::styled("  Token: ", Style::default().fg(p.tenue)),
                Span::styled(token.clone(), Style::default().fg(p.exito)),
            ]));
        }
        AuthConfig::Basic { usuario, clave } => {
            lineas.push(Line::from(vec![
                Span::styled("  Usuario: ", Style::default().fg(p.tenue)),
                Span::styled(usuario.clone(), Style::default().fg(p.texto)),
            ]));
            lineas.push(Line::from(vec![
                Span::styled("  Clave:   ", Style::default().fg(p.tenue)),
                Span::styled("•".repeat(clave.chars().count().max(4)), Style::default().fg(p.aviso)),
            ]));
        }
        AuthConfig::ApiKey { clave, valor, en_header } => {
            lineas.push(Line::from(vec![
                Span::styled("  Clave: ", Style::default().fg(p.tenue)),
                Span::styled(clave.clone(), Style::default().fg(p.azul)),
                Span::styled(
                    if *en_header { "  (Header)" } else { "  (Query)" },
                    Style::default().fg(p.tenue),
                ),
            ]));
            lineas.push(Line::from(vec![
                Span::styled("  Valor: ", Style::default().fg(p.tenue)),
                Span::styled(valor.clone(), Style::default().fg(p.exito)),
            ]));
        }
    }
    lineas.push(Line::from(""));
    lineas.push(Line::from(Span::styled(
        "  [a] Cambiar tipo de auth   ·   [Enter] Editar credenciales",
        Style::default().fg(p.tenue),
    )));
    f.render_widget(Paragraph::new(lineas), area);
}

fn dibujar_panel_body(f: &mut Frame, app: &mut App, pet: &crate::tipos::Peticion, area: Rect, p: &Paleta) {
    let editando = app.modo == Modo::EditarBody;
    if !editando && pet.body_tipo == crate::tipos::TipoBody::Ninguno && pet.body.trim().is_empty() {
        f.render_widget(
            Paragraph::new(vec![
                Line::from(""),
                Line::from(Span::styled(
                    "  Sin cuerpo (Ninguno). Pulsa [t] para cambiar tipo o [i] para escribir JSON.",
                    Style::default().fg(p.tenue),
                )),
            ]),
            area,
        );
        return;
    }

    if editando {
        let alto = area.height as usize;
        if app.ed_linea < app.ed_scroll {
            app.ed_scroll = app.ed_linea;
        } else if app.ed_linea >= app.ed_scroll + alto {
            app.ed_scroll = app.ed_linea + 1 - alto;
        }
        let mut lineas = Vec::new();
        for (i, txt) in app.ed_lineas.iter().enumerate().skip(app.ed_scroll).take(alto) {
            let cur = i == app.ed_linea;
            let bg = if cur { p.panel } else { p.canvas };
            lineas.push(Line::from(vec![
                Span::styled(
                    format!("{:>3} ", i + 1),
                    Style::default().fg(if cur { p.acento } else { p.borde }).bg(bg),
                ),
                Span::styled(txt.clone(), Style::default().fg(p.texto).bg(bg)),
            ]));
        }
        f.render_widget(Paragraph::new(lineas), area);

        let pref_w: usize = app
            .ed_lineas
            .get(app.ed_linea)
            .map(|l| l.chars().take(app.ed_col).collect::<String>().width())
            .unwrap_or(0);
        let cx = area.x + 4 + (pref_w as u16).min(area.width.saturating_sub(5));
        let cy = area.y + (app.ed_linea - app.ed_scroll) as u16;
        if cy < area.y + area.height {
            f.set_cursor_position((cx, cy));
        }
    } else {
        let vis: Vec<Line<'static>> = resaltar_json(&pet.body, p, "")
            .into_iter()
            .skip(app.ed_scroll)
            .take(area.height as usize)
            .collect();
        f.render_widget(Paragraph::new(vis), area);
    }
}

fn dibujar_respuesta(f: &mut Frame, app: &mut App, area: Rect, p: &Paleta) {
    app.area_respuesta = area;
    app.hits_tab_res.clear();
    let enf = app.foco == PanelFoco::Respuesta;

    let bloque = Block::default()
        .title(" Respuesta ")
        .title_style(
            Style::default()
                .fg(if enf { p.acento } else { p.tenue })
                .add_modifier(Modifier::BOLD),
        )
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(if enf { p.borde_activo } else { p.borde }))
        .style(Style::default().bg(p.canvas).fg(p.texto));
    let inner = bloque.inner(area);
    f.render_widget(bloque, area);

    let partes = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1), Constraint::Min(3)])
        .split(inner);

    let hdr_cnt = app.respuesta.as_ref().map(|r| r.headers.len()).unwrap_or(0);
    let tabs = [
        (TabRespuesta::Cuerpo, " 5 Cuerpo ".to_string()),
        (TabRespuesta::Headers, format!(" 6 Headers({}) ", hdr_cnt)),
        (TabRespuesta::Curl, " 7 cURL ".to_string()),
    ];
    let mut tab_sp = vec![Span::raw(" ")];
    let mut tx = partes[0].x + 1;
    for (tab, lbl) in tabs {
        let act = app.tab_res == tab;
        let w_lbl = lbl.width() as u16;
        app.hits_tab_res
            .push((Rect::new(tx, partes[0].y, w_lbl, 1), tab));
        tx += w_lbl + 1;
        tab_sp.push(Span::styled(
            lbl,
            if act {
                Style::default()
                    .fg(p.acento_oscuro)
                    .bg(p.acento)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(p.tenue).bg(p.panel)
            },
        ));
        tab_sp.push(Span::raw(" "));
    }

    let angosto = partes[0].width < 68;
    let mut meta_sp = Vec::new();
    if let Some(r) = &app.respuesta {
        if r.status > 0 {
            let col = color_status(r.status, p);
            let st_txt = if angosto {
                format!(" {} ", r.status)
            } else {
                format!(" {} {} ", r.status, r.status_texto)
            };
            meta_sp.push(Span::styled(
                st_txt,
                Style::default()
                    .fg(p.acento_oscuro)
                    .bg(col)
                    .add_modifier(Modifier::BOLD),
            ));
            let info_txt = if angosto {
                format!(" {}ms ", r.duracion_ms)
            } else {
                format!("  {} ms  ·  {} ", r.duracion_ms, formato_tamano(r.bytes))
            };
            meta_sp.push(Span::styled(info_txt, Style::default().fg(p.tenue)));
        } else if r.error.is_some() {
            meta_sp.push(Span::styled(
                " ERROR ",
                Style::default()
                    .fg(p.acento_oscuro)
                    .bg(p.peligro)
                    .add_modifier(Modifier::BOLD),
            ));
        }
    }

    let meta_w: u16 = if angosto { 14 } else { 34 };
    let top_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(35), Constraint::Length(meta_w)])
        .split(partes[0]);
    f.render_widget(Paragraph::new(Line::from(tab_sp)), top_cols[0]);
    f.render_widget(
        Paragraph::new(Line::from(meta_sp)).alignment(Alignment::Right),
        top_cols[1],
    );

    let sep_txt = if app.modo == Modo::BuscarRespuesta || !app.busqueda_res.is_empty() {
        format!(
            " Buscar: {}{}",
            app.busqueda_res,
            if app.modo == Modo::BuscarRespuesta { "▍" } else { "" }
        )
    } else {
        "─".repeat(partes[1].width as usize)
    };
    f.render_widget(
        Paragraph::new(Span::styled(
            sep_txt,
            Style::default().fg(if app.modo == Modo::BuscarRespuesta {
                p.acento
            } else {
                p.borde
            }),
        )),
        partes[1],
    );

    if app.tab_res == TabRespuesta::Curl {
        if let Some(pet) = app.peticion_actual() {
            let curl = generar_curl(pet, app.entorno_actual());
            let mut lineas = vec![Line::from("")];
            for l in curl.lines() {
                lineas.push(Line::from(Span::styled(
                    format!("  {l}"),
                    Style::default().fg(p.exito),
                )));
            }
            lineas.push(Line::from(""));
            lineas.push(Line::from(Span::styled(
                "  Pulsa [^K] para copiar este comando cURL al portapapeles",
                Style::default().fg(p.tenue),
            )));
            f.render_widget(Paragraph::new(lineas), partes[2]);
        }
        return;
    }

    let Some(resp) = &app.respuesta else {
        f.render_widget(
            Paragraph::new(vec![
                Line::from(""),
                Line::from(Span::styled(
                    "  Pulsa [s] o [F5] para enviar la petición actual.",
                    Style::default().fg(p.tenue),
                )),
            ]),
            partes[2],
        );
        return;
    };

    if let Some(err) = &resp.error {
        f.render_widget(
            Paragraph::new(vec![
                Line::from(""),
                Line::from(Span::styled(
                    format!("  ✖ {err}"),
                    Style::default().fg(p.peligro).add_modifier(Modifier::BOLD),
                )),
            ]),
            partes[2],
        );
        return;
    }

    match app.tab_res {
        TabRespuesta::Cuerpo => {
            let lineas = if resp.es_json {
                resaltar_json(&resp.cuerpo, p, &app.busqueda_res)
            } else {
                resp.cuerpo
                    .lines()
                    .enumerate()
                    .map(|(i, l)| {
                        Line::from(vec![
                            Span::styled(format!("{:>4} ", i + 1), Style::default().fg(p.borde)),
                            Span::styled(l.to_string(), Style::default().fg(p.texto)),
                        ])
                    })
                    .collect()
            };
            let max_sc = lineas.len().saturating_sub(partes[2].height as usize);
            if app.scroll_res > max_sc {
                app.scroll_res = max_sc;
            }
            let vis: Vec<Line<'static>> = lineas
                .into_iter()
                .skip(app.scroll_res)
                .take(partes[2].height as usize)
                .collect();
            f.render_widget(Paragraph::new(vis), partes[2]);
        }
        TabRespuesta::Headers => {
            let col_k = 28usize;
            let mut lineas = Vec::new();
            for (k, v) in resp.headers.iter().skip(app.scroll_res).take(partes[2].height as usize) {
                let ks = recortar(k, col_k);
                let pad = col_k.saturating_sub(ks.width());
                lineas.push(Line::from(vec![
                    Span::styled("  ", Style::default()),
                    Span::styled(ks, Style::default().fg(p.azul).add_modifier(Modifier::BOLD)),
                    Span::styled(" ".repeat(pad), Style::default()),
                    Span::styled(" : ", Style::default().fg(p.borde)),
                    Span::styled(v.clone(), Style::default().fg(p.texto)),
                ]));
            }
            f.render_widget(Paragraph::new(lineas), partes[2]);
        }
        TabRespuesta::Curl => {}
    }
}

fn dibujar_barra_inferior(f: &mut Frame, app: &App, area: Rect, p: &Paleta) {
    let st = Style::default().bg(p.sidebar).fg(p.tenue);
    let items: &[(&str, &str)] = match app.modo {
        Modo::EditarUrl => &[("⏎", "Guardar URL"), ("^⏎", "Guardar y enviar"), ("Esc", "Cancelar")],
        Modo::EditarBody => &[("^B", "Formatear JSON"), ("^S", "Guardar"), ("^E", "$EDITOR"), ("Esc", "Listo")],
        Modo::BuscarRespuesta => &[("⏎", "Aceptar"), ("Esc", "Limpiar")],
        _ => &[
            ("s/F5", "Enviar"),
            ("P", "Proy."),
            ("e", "Entorno"),
            ("m/u", "URL"),
            ("1-7", "Tabs"),
            ("n/I", "Nueva/cURL"),
            ("v", "Split"),
            ("^K/^Y", "cURL/Cop."),
            ("F2", "Tema"),
            ("?", "Ayuda"),
            ("q", "Salir"),
        ],
    };

    let mut spans = vec![Span::styled(" ", st)];
    for (i, (k, d)) in items.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled(" · ", Style::default().fg(p.borde).bg(p.sidebar)));
        }
        spans.push(Span::styled(
            *k,
            Style::default()
                .fg(p.acento)
                .bg(p.sidebar)
                .add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(format!(" {d}"), st));
    }
    f.render_widget(Paragraph::new(Line::from(spans)).style(st), area);
}

fn dibujar_modal_simple(f: &mut Frame, tit: &str, desc: &str, val: &str, area: Rect, p: &Paleta) {
    let r = centrar_rect(area, 68.min(area.width.saturating_sub(4)), 7);
    f.render_widget(Clear, r);
    let bloque = Block::default()
        .title(tit)
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(p.acento))
        .style(Style::default().bg(p.panel).fg(p.texto));
    let inner = bloque.inner(r);
    f.render_widget(bloque, r);
    let lineas = vec![
        Line::from(Span::styled(format!("  {desc}"), Style::default().fg(p.tenue))),
        Line::from(""),
        Line::from(Span::styled(
            format!("  {val}▍"),
            Style::default().fg(p.texto).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "  [⏎] Confirmar   ·   [Esc] Cancelar",
            Style::default().fg(p.tenue),
        )),
    ];
    f.render_widget(Paragraph::new(lineas), inner);
}

#[allow(clippy::too_many_arguments)]
fn dibujar_modal_doble(
    f: &mut Frame,
    tit: &str,
    l1: &str,
    v1: &str,
    l2: &str,
    v2: &str,
    campo: usize,
    area: Rect,
    p: &Paleta,
) {
    let r = centrar_rect(area, 64.min(area.width.saturating_sub(4)), 10);
    f.render_widget(Clear, r);
    let bloque = Block::default()
        .title(tit)
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(p.acento))
        .style(Style::default().bg(p.panel).fg(p.texto));
    let inner = bloque.inner(r);
    f.render_widget(bloque, r);
    let cur1 = if campo == 0 { "▍" } else { "" };
    let cur2 = if campo == 1 { "▍" } else { "" };
    let lineas = vec![
        Line::from(Span::styled(format!("  {l1}"), Style::default().fg(p.tenue))),
        Line::from(Span::styled(
            format!("  {v1}{cur1}"),
            Style::default()
                .fg(if campo == 0 { p.acento } else { p.texto })
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(format!("  {l2}"), Style::default().fg(p.tenue))),
        Line::from(Span::styled(
            format!("  {v2}{cur2}"),
            Style::default()
                .fg(if campo == 1 { p.acento } else { p.texto })
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "  [Tab] Cambiar campo   ·   [⏎] Guardar   ·   [Esc] Cancelar",
            Style::default().fg(p.tenue),
        )),
    ];
    f.render_widget(Paragraph::new(lineas), inner);
}

fn dibujar_modal_entornos(f: &mut Frame, app: &App, area: Rect, p: &Paleta) {
    let total_vars = app.entorno_actual().map(|e| e.variables.len()).unwrap_or(0);
    let h = (total_vars as u16 + 8).clamp(11, 22).min(area.height.saturating_sub(4));
    let r = centrar_rect(area, 80.min(area.width.saturating_sub(4)), h);
    f.render_widget(Clear, r);
    let tit = if total_vars > 0 {
        format!(
            " Entornos y {{{{variables}}}} ({}/{}) ",
            (app.sel_entorno_var + 1).min(total_vars),
            total_vars
        )
    } else {
        " Entornos y {{variables}} ".to_string()
    };
    let bloque = Block::default()
        .title(tit)
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(p.acento))
        .style(Style::default().bg(p.panel).fg(p.texto));
    let inner = bloque.inner(r);
    f.render_widget(bloque, r);

    let zonas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2), // Pestañas de entornos
            Constraint::Min(2),    // Lista de variables
            Constraint::Length(1), // Separador
            Constraint::Length(2), // Pie anclado
        ])
        .split(inner);

    let mut tabs = vec![Span::raw("  ")];
    for (i, e) in app.config.entornos.iter().enumerate() {
        let act = i == app.config.entorno_activo;
        tabs.push(Span::styled(
            format!(" {} ", e.nombre),
            if act {
                Style::default()
                    .fg(p.acento_oscuro)
                    .bg(p.acento)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(p.tenue).bg(p.sidebar)
            },
        ));
        tabs.push(Span::raw(" "));
    }
    f.render_widget(Paragraph::new(Line::from(tabs)), zonas[0]);

    let max_vars = zonas[1].height as usize;
    let mut lineas = Vec::new();
    if let Some(env) = app.entorno_actual() {
        if env.variables.is_empty() {
            lineas.push(Line::from(Span::styled(
                "  Sin variables en este entorno · pulsa [a] para añadir una.",
                Style::default().fg(p.tenue),
            )));
        } else {
            let off = if app.sel_entorno_var >= max_vars && max_vars > 0 {
                (app.sel_entorno_var + 1 - max_vars)
                    .min(env.variables.len().saturating_sub(max_vars))
            } else {
                0
            };
            let max_val_w = (zonas[1].width as usize).saturating_sub(30).max(16);
            for (i, v) in env
                .variables
                .iter()
                .enumerate()
                .skip(off)
                .take(max_vars)
            {
                let sel = i == app.sel_entorno_var;
                let bg = if sel { p.sel } else { p.panel };
                lineas.push(Line::from(vec![
                    Span::styled(if sel { " ▸ " } else { "   " }, Style::default().fg(p.acento).bg(bg)),
                    Span::styled(
                        if v.activo { "☑ " } else { "☐ " },
                        Style::default().fg(if v.activo { p.exito } else { p.tenue }).bg(bg),
                    ),
                    Span::styled(format!("{{{{{}}}}}", v.clave), Style::default().fg(p.azul).bg(bg)),
                    Span::styled(" = ", Style::default().fg(p.tenue).bg(bg)),
                    Span::styled(recortar(&v.valor, max_val_w), Style::default().fg(p.texto).bg(bg)),
                ]));
            }
        }
    }
    f.render_widget(Paragraph::new(lineas), zonas[1]);

    f.render_widget(
        Paragraph::new(Span::styled(
            "─".repeat(zonas[2].width as usize),
            Style::default().fg(p.borde),
        )),
        zonas[2],
    );
    f.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(
                "  [⏎/e] Editar  ·  [a] Nueva var  ·  [d] Borrar  ·  [Espacio] Activar",
                Style::default().fg(p.tenue),
            )),
            Line::from(Span::styled(
                "  [←/→] Entorno  ·  [n] Nuevo  ·  [D] Borrar entorno  ·  [Esc] Cerrar",
                Style::default().fg(p.tenue),
            )),
        ]),
        zonas[3],
    );
}

fn dibujar_modal_proyectos(f: &mut Frame, app: &App, area: Rect, p: &Paleta) {
    let h = (app.proyectos.len() as u16 + 6)
        .clamp(7, 20)
        .min(area.height.saturating_sub(4));
    let w = 72.min(area.width.saturating_sub(4));
    let r = centrar_rect(area, w, h);
    f.render_widget(Clear, r);
    let bloque = Block::default()
        .title(format!(" Proyectos ({}) ", app.proyectos.len()))
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(p.azul))
        .style(Style::default().bg(p.panel).fg(p.texto));
    let inner = bloque.inner(r);
    f.render_widget(bloque, r);

    let zonas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(2),    // Lista de proyectos
            Constraint::Length(1), // Separador
            Constraint::Length(1), // Pie anclado
        ])
        .split(inner);

    let max_proys = zonas[0].height.saturating_sub(1) as usize;
    let off = if app.sel_proyecto_modal >= max_proys && max_proys > 0 {
        (app.sel_proyecto_modal + 1 - max_proys)
            .min(app.proyectos.len().saturating_sub(max_proys))
    } else {
        0
    };
    let iw = zonas[0].width as usize;
    let nom_w = iw.saturating_sub(24).max(16);

    let mut lineas = vec![Line::from("")];
    for (i, proy) in app
        .proyectos
        .iter()
        .enumerate()
        .skip(off)
        .take(max_proys)
    {
        let sel = i == app.sel_proyecto_modal;
        let act = i == app.proyecto_activo;
        let bg = if sel { p.sel } else { p.panel };
        let cnt = app.peticiones.iter().filter(|x| x.proyecto == *proy).count();
        let nom = recortar(proy, nom_w);
        let cnt_txt = format!("{:>4} endpoints", cnt);
        let mark = if act { "  ✔ " } else { "    " };
        let pad = iw.saturating_sub(5 + nom.width() + cnt_txt.width() + mark.width());
        lineas.push(Line::from(vec![
            Span::styled(
                if sel { " ▸ " } else { "   " },
                Style::default().fg(p.acento).bg(bg),
            ),
            Span::styled("◆ ", Style::default().fg(p.azul).bg(bg)),
            Span::styled(
                nom,
                Style::default()
                    .fg(if sel || act { p.texto } else { p.tenue })
                    .bg(bg)
                    .add_modifier(if sel || act { Modifier::BOLD } else { Modifier::empty() }),
            ),
            Span::styled(" ".repeat(pad), Style::default().bg(bg)),
            Span::styled(cnt_txt, Style::default().fg(p.tenue).bg(bg)),
            Span::styled(mark, Style::default().fg(p.exito).bg(bg).add_modifier(Modifier::BOLD)),
        ]));
    }
    f.render_widget(Paragraph::new(lineas), zonas[0]);

    f.render_widget(
        Paragraph::new(Span::styled(
            "─".repeat(zonas[1].width as usize),
            Style::default().fg(p.borde),
        )),
        zonas[1],
    );
    f.render_widget(
        Paragraph::new(Span::styled(
            "  [⏎] Abrir  ·  [n] Nuevo  ·  [[ / ]] Cambiar  ·  [Esc] Cerrar",
            Style::default().fg(p.tenue),
        )),
        zonas[2],
    );
}

fn dibujar_modal_ayuda(f: &mut Frame, area: Rect, p: &Paleta) {
    let r = centrar_rect(area, 82.min(area.width.saturating_sub(4)), 21);
    f.render_widget(Clear, r);
    let bloque = Block::default()
        .title(" Atajos de termi-api ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(p.acento))
        .style(Style::default().bg(p.panel).fg(p.texto));
    let inner = bloque.inner(r);
    f.render_widget(bloque, r);

    let atajos = [
        ("s / F5 / ^Enter", "Enviar la petición HTTP actual"),
        ("m / u", "Cambiar método HTTP / Editar URL con {{variables}}"),
        ("1 / 2 / 3 / 4", "Pestañas de Petición (Params, Headers, Auth, Body)"),
        ("5 / 6 / 7", "Pestañas de Respuesta (Cuerpo, Headers, cURL)"),
        ("a / Espacio / d", "Añadir / Activar / Eliminar en Params, Headers o Auth"),
        ("i / ^B / ^E", "Editor Body JSON / Formatear JSON / Abrir en $EDITOR"),
        ("n / r / D / d", "Nueva petición / Renombrar / Duplicar / Papelera"),
        ("I / ^K", "Importar desde cURL / Copiar petición como cURL"),
        ("P  o  [ / ]", "Selector de Proyectos / Cambiar de proyecto rápido"),
        ("c (en lista)", "Colapsar o expandir carpeta del proyecto actual"),
        ("e / H", "Entornos y {{variables}} / Ver Historial"),
        ("v / Ctrl+L", "Alternar split vertical-horizontal / Ocultar sidebar"),
        ("/  o  Ctrl+F", "Buscar dentro de la respuesta JSON o texto"),
        ("Ctrl+Y / Clic der.", "Copiar respuesta completa al portapapeles"),
        ("Tab / F2 / q", "Alternar panel / Cambiar tema (5) / Salir"),
    ];

    let mut lineas = Vec::new();
    for (k, d) in atajos {
        lineas.push(Line::from(vec![
            Span::styled(
                format!("  {k:<21}"),
                Style::default().fg(p.acento).add_modifier(Modifier::BOLD),
            ),
            Span::styled(d, Style::default().fg(p.texto)),
        ]));
    }
    lineas.push(Line::from(""));
    lineas.push(Line::from(Span::styled(
        "  Pulsa Esc o Enter para cerrar",
        Style::default().fg(p.tenue),
    )));
    f.render_widget(Paragraph::new(lineas), inner);
}

fn color_status(status: u16, p: &Paleta) -> ratatui::style::Color {
    match status {
        200..=299 => p.exito,
        300..=399 => p.azul,
        400..=499 => p.aviso,
        _ => p.peligro,
    }
}

fn partir_variables(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(ini) = rest.find("{{") {
        if ini > 0 {
            out.push(rest[..ini].to_string());
        }
        if let Some(fin) = rest[ini + 2..].find("}}") {
            let end = ini + 2 + fin + 2;
            out.push(rest[ini..end].to_string());
            rest = &rest[end..];
        } else {
            out.push(rest[ini..].to_string());
            return out;
        }
    }
    if !rest.is_empty() {
        out.push(rest.to_string());
    }
    out
}

fn centrar_rect(area: Rect, w: u16, h: u16) -> Rect {
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    Rect::new(x, y, w.min(area.width), h.min(area.height))
}

fn recortar(s: &str, max_w: usize) -> String {
    if max_w == 0 {
        return String::new();
    }
    if s.width() <= max_w {
        return s.to_string();
    }
    let mut out = String::new();
    let mut w = 0;
    let lim = max_w.saturating_sub(1);
    for ch in s.chars() {
        let cw = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0);
        if w + cw > lim {
            break;
        }
        out.push(ch);
        w += cw;
    }
    out.push('…');
    out
}
