use crate::almacen::{cargar_workspace, crear_proyecto, eliminar_peticion, guardar_peticion};
use crate::cliente::{ejecutar_peticion, generar_curl, importar_curl};
use crate::estado::{copiar_al_portapapeles, ConfigApp};
use crate::tipos::{
    ahora_unix, hora_actual, AuthConfig, Entorno, Metodo, Modo, PanelFoco, ParKV, Peticion,
    RegistroHistorial, RespuestaHttp, TabPeticion, TabRespuesta, TipoBody,
};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct HitRect {
    pub rect: Rect,
    pub id: usize,
}

pub struct App {
    pub raiz: PathBuf,
    pub config: ConfigApp,
    pub es_demo: bool,
    pub salir: bool,
    pub abrir_body_editor: bool,

    pub proyectos: Vec<String>,
    pub proyecto_activo: usize,
    pub sel_proyecto_modal: usize,
    pub carpetas_colapsadas: HashSet<String>,

    pub peticiones: Vec<Peticion>,
    pub sel_peticion: usize,
    pub historial: Vec<RegistroHistorial>,
    pub mostrar_historial: bool,

    pub foco: PanelFoco,
    pub tab_req: TabPeticion,
    pub tab_res: TabRespuesta,
    pub modo: Modo,

    // Selección interna en Params / Headers
    pub sel_kv: usize,

    // Editor URL
    pub url_buf: String,

    // Editor Body integrado
    pub ed_lineas: Vec<String>,
    pub ed_linea: usize,
    pub ed_col: usize,
    pub ed_scroll: usize,

    // Respuesta actual y worker async
    pub respuesta: Option<RespuestaHttp>,
    pub enviando: bool,
    pub tick: usize,
    pub rx_http: Option<Receiver<RespuestaHttp>>,
    pub scroll_res: usize,
    pub busqueda_res: String,

    // Modales
    pub input_a: String,
    pub input_b: String,
    pub campo_modal: usize, // 0 = input_a, 1 = input_b
    pub editando_indice: Option<usize>,
    pub sel_entorno_var: usize,

    // Áreas y hitboxes de ratón
    pub area_sidebar: Rect,
    pub area_peticion: Rect,
    pub area_respuesta: Rect,
    pub hit_proyecto: Rect,
    pub hit_entorno: Rect,
    pub hit_metodo: Rect,
    pub hit_url: Rect,
    pub hit_enviar: Rect,
    pub hits_sidebar: Vec<HitRect>,
    pub hits_carpetas: Vec<(Rect, String)>,
    pub hits_tab_req: Vec<(Rect, TabPeticion)>,
    pub hits_tab_res: Vec<(Rect, TabRespuesta)>,

    pub toast: Option<(String, Instant)>,
}

impl App {
    pub fn nuevo(raiz: PathBuf, es_demo: bool) -> Self {
        let mut config = ConfigApp::cargar();
        let (proyectos, peticiones, respuesta, historial) = if es_demo {
            config.entornos = entornos_demo();
            config.entorno_activo = 0;
            (
                vec!["SoyResponsable".into(), "GitHub API".into()],
                peticiones_demo(),
                Some(respuesta_demo()),
                historial_demo(),
            )
        } else {
            let (proys, pets, envs_col) = cargar_workspace(&raiz);
            if !envs_col.is_empty() {
                // Quitar entornos de ejemplo si aún tienen los valores dummy iniciales
                config.entornos.retain(|e| {
                    let es_dummy_dev = e.nombre == "Desarrollo"
                        && e.variables.iter().any(|v| v.valor.contains("jsonplaceholder.typicode.com"));
                    let es_dummy_prod = e.nombre == "Producción"
                        && e.variables.iter().any(|v| v.valor.contains("api.ejemplo.com"));
                    !es_dummy_dev && !es_dummy_prod
                });
            }
            for env_c in envs_col {
                if let Some(pos) = config
                    .entornos
                    .iter()
                    .position(|e| e.nombre.eq_ignore_ascii_case(&env_c.nombre))
                {
                    for v in env_c.variables {
                        if !config.entornos[pos]
                            .variables
                            .iter()
                            .any(|ex| ex.clave == v.clave)
                        {
                            config.entornos[pos].variables.push(v);
                        }
                    }
                    config.entorno_activo = pos;
                } else {
                    config.entornos.insert(0, env_c);
                    config.entorno_activo = 0;
                }
            }
            if config.entorno_activo >= config.entornos.len() {
                config.entorno_activo = 0;
            }
            (proys, pets, None, Vec::new())
        };

        let mut app = Self {
            raiz,
            config,
            es_demo,
            salir: false,
            abrir_body_editor: false,
            proyectos,
            proyecto_activo: 0,
            sel_proyecto_modal: 0,
            carpetas_colapsadas: HashSet::new(),
            peticiones,
            sel_peticion: 0,
            historial,
            mostrar_historial: false,
            foco: PanelFoco::Peticion,
            tab_req: TabPeticion::Params,
            tab_res: TabRespuesta::Cuerpo,
            modo: Modo::Normal,
            sel_kv: 0,
            url_buf: String::new(),
            ed_lineas: vec![String::new()],
            ed_linea: 0,
            ed_col: 0,
            ed_scroll: 0,
            respuesta,
            enviando: false,
            tick: 0,
            rx_http: None,
            scroll_res: 0,
            busqueda_res: String::new(),
            input_a: String::new(),
            input_b: String::new(),
            campo_modal: 0,
            editando_indice: None,
            sel_entorno_var: 0,
            area_sidebar: Rect::default(),
            area_peticion: Rect::default(),
            area_respuesta: Rect::default(),
            hit_proyecto: Rect::default(),
            hit_entorno: Rect::default(),
            hit_metodo: Rect::default(),
            hit_url: Rect::default(),
            hit_enviar: Rect::default(),
            hits_sidebar: Vec::new(),
            hits_carpetas: Vec::new(),
            hits_tab_req: Vec::new(),
            hits_tab_res: Vec::new(),
            toast: None,
        };
        app.seleccionar_proyecto(0);
        app
    }

    pub fn proyecto_actual(&self) -> &str {
        self.proyectos
            .get(self.proyecto_activo)
            .map(|s| s.as_str())
            .unwrap_or("General")
    }

    pub fn peticiones_del_proyecto(&self) -> Vec<usize> {
        let proy = self.proyecto_actual();
        self.peticiones
            .iter()
            .enumerate()
            .filter(|(_, p)| p.proyecto == proy)
            .map(|(i, _)| i)
            .collect()
    }

    pub fn peticiones_visibles(&self) -> Vec<usize> {
        let proy = self.proyecto_actual();
        self.peticiones
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                p.proyecto == proy
                    && !self
                        .carpetas_colapsadas
                        .contains(&format!("{proy}::{}", p.coleccion))
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn seleccionar_proyecto(&mut self, idx: usize) {
        if self.proyectos.is_empty() {
            return;
        }
        self.proyecto_activo = idx.min(self.proyectos.len() - 1);
        let proy = self.proyecto_actual().to_string();
        // Activar el entorno del proyecto si existe uno con su mismo nombre
        if let Some(e_pos) = self
            .config
            .entornos
            .iter()
            .position(|e| e.nombre.eq_ignore_ascii_case(&proy))
        {
            self.config.entorno_activo = e_pos;
        }
        if let Some(&primera) = self.peticiones_del_proyecto().first() {
            self.sel_peticion = primera;
        }
        self.sincronizar_actual();
    }

    pub fn entorno_actual(&self) -> Option<&Entorno> {
        self.config.entornos.get(self.config.entorno_activo)
    }

    pub fn peticion_actual(&self) -> Option<&Peticion> {
        self.peticiones.get(self.sel_peticion)
    }

    pub fn peticion_actual_mut(&mut self) -> Option<&mut Peticion> {
        self.peticiones.get_mut(self.sel_peticion)
    }

    pub fn sincronizar_actual(&mut self) {
        if let Some(p) = self.peticion_actual().cloned() {
            self.url_buf = p.url;
            self.ed_lineas = if p.body.is_empty() {
                vec![String::new()]
            } else {
                p.body.lines().map(|s| s.to_string()).collect()
            };
            self.ed_linea = 0;
            self.ed_col = 0;
            self.ed_scroll = 0;
            self.sel_kv = 0;
        }
    }

    pub fn persistir_actual(&mut self) {
        if self.es_demo {
            return;
        }
        if let Some(p) = self.peticion_actual().cloned() {
            let _ = guardar_peticion(&self.raiz, &p);
        }
    }

    pub fn toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    pub fn tick_update(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        if let Some((_, t)) = &self.toast {
            if t.elapsed() > Duration::from_secs(3) {
                self.toast = None;
            }
        }
        let recibida = if let Some(rx) = &self.rx_http {
            rx.try_recv().ok()
        } else {
            None
        };
        if let Some(resp) = recibida {
            self.enviando = false;
            self.rx_http = None;
            self.scroll_res = 0;
            if let Some(p) = self.peticion_actual() {
                self.historial.insert(
                    0,
                    RegistroHistorial {
                        hora: hora_actual(),
                        metodo: p.metodo,
                        url: resp.url_final.clone(),
                        status: resp.status,
                        duracion_ms: resp.duracion_ms,
                    },
                );
                self.historial.truncate(40);
            }
            if let Some(err) = &resp.error {
                self.toast(err.clone());
            } else {
                self.toast(format!("{} {} · {} ms", resp.status, resp.status_texto, resp.duracion_ms));
            }
            self.respuesta = Some(resp);
        }
    }

    pub fn enviar_peticion_actual(&mut self) {
        let Some(pet) = self.peticion_actual().cloned() else {
            return;
        };
        if self.enviando {
            return;
        }
        let env = self.entorno_actual().cloned();
        let (tx, rx) = mpsc::channel();
        self.enviando = true;
        self.rx_http = Some(rx);
        self.toast(format!("Enviando {} …", pet.metodo.as_str()));

        std::thread::spawn(move || {
            let resp = ejecutar_peticion(&pet, env.as_ref());
            let _ = tx.send(resp);
        });
    }

    pub fn manejar_tecla(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);

        // Enviar siempre disponible con F5 o Ctrl+Enter (o Ctrl+R en modo normal)
        if key.code == KeyCode::F(5)
            || (ctrl && matches!(key.code, KeyCode::Enter | KeyCode::Char('s')) && self.modo == Modo::Normal)
        {
            self.enviar_peticion_actual();
            return;
        }

        match self.modo {
            Modo::Normal => self.tecla_normal(key),
            Modo::EditarUrl => self.tecla_editar_url(key),
            Modo::EditarBody => self.tecla_editar_body(key),
            Modo::BuscarRespuesta => self.tecla_buscar_res(key),
            Modo::ModalNuevaPeticion => self.tecla_modal_nueva(key),
            Modo::ModalRenombrar => self.tecla_modal_renombrar(key),
            Modo::ModalNuevoKV => self.tecla_modal_kv(key),
            Modo::ModalAuth => self.tecla_modal_auth(key),
            Modo::ModalEntornos => self.tecla_modal_entornos(key),
            Modo::ModalEditarVar => self.tecla_modal_editar_var(key),
            Modo::ModalNuevoEntorno => self.tecla_modal_nuevo_entorno(key),
            Modo::ModalProyectos => self.tecla_modal_proyectos(key),
            Modo::ModalNuevoProyecto => self.tecla_modal_nuevo_proyecto(key),
            Modo::ModalImportCurl => self.tecla_modal_curl(key),
            Modo::Ayuda => {
                if matches!(key.code, KeyCode::Esc | KeyCode::Enter | KeyCode::Char('?') | KeyCode::Char('q')) {
                    self.modo = Modo::Normal;
                }
            }
        }
    }

    fn tecla_normal(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl {
            match key.code {
                KeyCode::Char('c') => self.salir = true,
                KeyCode::Char('l') => {
                    self.config.mostrar_sidebar = !self.config.mostrar_sidebar;
                    self.config.guardar();
                }
                KeyCode::Char('y') => self.copiar_respuesta(),
                KeyCode::Char('k') => self.copiar_curl(),
                KeyCode::Char('e') => self.abrir_body_editor = true,
                KeyCode::Char('b') => self.formatear_body_json(),
                KeyCode::Char('f') => {
                    self.modo = Modo::BuscarRespuesta;
                    self.foco = PanelFoco::Respuesta;
                }
                _ => {}
            }
            return;
        }

        match key.code {
            KeyCode::Char('q') => self.salir = true,
            KeyCode::Char('?') => self.modo = Modo::Ayuda,
            KeyCode::F(2) => {
                self.config.tema = self.config.tema.siguiente();
                self.config.guardar();
                self.toast(format!("Tema: {}", self.config.tema.nombre()));
            }
            KeyCode::Tab => {
                self.foco = match self.foco {
                    PanelFoco::Colecciones => PanelFoco::Peticion,
                    PanelFoco::Peticion => PanelFoco::Respuesta,
                    PanelFoco::Respuesta => {
                        if self.config.mostrar_sidebar {
                            PanelFoco::Colecciones
                        } else {
                            PanelFoco::Peticion
                        }
                    }
                };
            }
            KeyCode::BackTab => {
                self.foco = match self.foco {
                    PanelFoco::Colecciones => PanelFoco::Respuesta,
                    PanelFoco::Peticion => {
                        if self.config.mostrar_sidebar {
                            PanelFoco::Colecciones
                        } else {
                            PanelFoco::Respuesta
                        }
                    }
                    PanelFoco::Respuesta => PanelFoco::Peticion,
                };
            }
            KeyCode::Char('1') => {
                self.tab_req = TabPeticion::Params;
                self.foco = PanelFoco::Peticion;
                self.sel_kv = 0;
            }
            KeyCode::Char('2') => {
                self.tab_req = TabPeticion::Headers;
                self.foco = PanelFoco::Peticion;
                self.sel_kv = 0;
            }
            KeyCode::Char('3') => {
                self.tab_req = TabPeticion::Auth;
                self.foco = PanelFoco::Peticion;
            }
            KeyCode::Char('4') => {
                self.tab_req = TabPeticion::Body;
                self.foco = PanelFoco::Peticion;
            }
            KeyCode::Char('5') => {
                self.tab_res = TabRespuesta::Cuerpo;
                self.foco = PanelFoco::Respuesta;
                self.scroll_res = 0;
            }
            KeyCode::Char('6') => {
                self.tab_res = TabRespuesta::Headers;
                self.foco = PanelFoco::Respuesta;
                self.scroll_res = 0;
            }
            KeyCode::Char('7') => {
                self.tab_res = TabRespuesta::Curl;
                self.foco = PanelFoco::Respuesta;
                self.scroll_res = 0;
            }
            KeyCode::Char('s') => self.enviar_peticion_actual(),
            KeyCode::Char('m') => {
                if let Some(p) = self.peticion_actual_mut() {
                    p.metodo = p.metodo.siguiente();
                    let m = p.metodo.as_str();
                    self.persistir_actual();
                    self.toast(format!("Método: {m}"));
                }
            }
            KeyCode::Char('u') => {
                if let Some(p) = self.peticion_actual() {
                    self.url_buf = p.url.clone();
                    self.modo = Modo::EditarUrl;
                }
            }
            KeyCode::Char('v') => {
                self.config.split_horizontal = !self.config.split_horizontal;
                self.config.guardar();
                self.toast(if self.config.split_horizontal {
                    "Vista: Petición arriba / Respuesta abajo"
                } else {
                    "Vista: Petición izquierda / Respuesta derecha"
                });
            }
            KeyCode::Char('H') => {
                self.mostrar_historial = !self.mostrar_historial;
                self.foco = PanelFoco::Colecciones;
            }
            KeyCode::Char('e') | KeyCode::Char('E') => {
                self.sel_entorno_var = 0;
                self.modo = Modo::ModalEntornos;
            }
            KeyCode::Char('P') => {
                self.sel_proyecto_modal = self.proyecto_activo;
                self.modo = Modo::ModalProyectos;
            }
            KeyCode::Char('[') => {
                if self.proyectos.len() > 1 {
                    let prev = if self.proyecto_activo == 0 {
                        self.proyectos.len() - 1
                    } else {
                        self.proyecto_activo - 1
                    };
                    self.seleccionar_proyecto(prev);
                    self.toast(format!("Proyecto: {}", self.proyecto_actual()));
                }
            }
            KeyCode::Char(']') => {
                if self.proyectos.len() > 1 {
                    let next = (self.proyecto_activo + 1) % self.proyectos.len();
                    self.seleccionar_proyecto(next);
                    self.toast(format!("Proyecto: {}", self.proyecto_actual()));
                }
            }
            KeyCode::Char('c') if self.foco == PanelFoco::Colecciones => {
                if let Some(p) = self.peticion_actual().cloned() {
                    let clave = format!("{}::{}", p.proyecto, p.coleccion);
                    if !self.carpetas_colapsadas.remove(&clave) {
                        self.carpetas_colapsadas.insert(clave);
                    }
                }
            }
            KeyCode::Char('n') => {
                self.input_a.clear();
                self.input_b = self
                    .peticion_actual()
                    .map(|p| p.coleccion.clone())
                    .unwrap_or_else(|| "General".into());
                self.campo_modal = 0;
                self.modo = Modo::ModalNuevaPeticion;
            }
            KeyCode::Char('r') => {
                if let Some(p) = self.peticion_actual() {
                    self.input_a = p.nombre.clone();
                    self.modo = Modo::ModalRenombrar;
                }
            }
            KeyCode::Char('D') => self.duplicar_peticion(),
            KeyCode::Char('I') => {
                self.input_a.clear();
                self.modo = Modo::ModalImportCurl;
            }
            KeyCode::Char('/') => {
                self.modo = Modo::BuscarRespuesta;
                self.foco = PanelFoco::Respuesta;
            }
            KeyCode::Char('i') => {
                self.tab_req = TabPeticion::Body;
                self.foco = PanelFoco::Peticion;
                if let Some(p) = self.peticion_actual_mut() {
                    if p.body_tipo == TipoBody::Ninguno {
                        p.body_tipo = TipoBody::Json;
                    }
                }
                self.modo = Modo::EditarBody;
            }
            KeyCode::Char('t') if self.foco == PanelFoco::Peticion && self.tab_req == TabPeticion::Body => {
                if let Some(p) = self.peticion_actual_mut() {
                    p.body_tipo = p.body_tipo.siguiente();
                    let n = p.body_tipo.nombre();
                    self.persistir_actual();
                    self.toast(format!("Body: {n}"));
                }
            }
            KeyCode::Char('a') if self.foco == PanelFoco::Peticion => match self.tab_req {
                TabPeticion::Params | TabPeticion::Headers => {
                    self.input_a.clear();
                    self.input_b.clear();
                    self.campo_modal = 0;
                    self.editando_indice = None;
                    self.modo = Modo::ModalNuevoKV;
                }
                TabPeticion::Auth => {
                    if let Some(p) = self.peticion_actual_mut() {
                        p.auth = match p.auth {
                            AuthConfig::Ninguna => AuthConfig::Bearer {
                                token: "{{token}}".into(),
                            },
                            AuthConfig::Bearer { .. } => AuthConfig::Basic {
                                usuario: "usuario".into(),
                                clave: "".into(),
                            },
                            AuthConfig::Basic { .. } => AuthConfig::ApiKey {
                                clave: "X-API-Key".into(),
                                valor: "{{token}}".into(),
                                en_header: true,
                            },
                            AuthConfig::ApiKey { .. } => AuthConfig::Ninguna,
                        };
                        let et = p.auth.etiqueta();
                        self.persistir_actual();
                        self.toast(format!("Auth: {et}"));
                    }
                }
                TabPeticion::Body => {
                    self.modo = Modo::EditarBody;
                }
            },
            KeyCode::Char(' ') if self.foco == PanelFoco::Peticion => {
                self.alternar_kv_actual();
            }
            KeyCode::Char('d') => match self.foco {
                PanelFoco::Colecciones if !self.mostrar_historial => self.eliminar_peticion_actual(),
                PanelFoco::Peticion if matches!(self.tab_req, TabPeticion::Params | TabPeticion::Headers) => {
                    self.eliminar_kv_actual();
                }
                _ => {}
            },
            KeyCode::Enter => match self.foco {
                PanelFoco::Colecciones => {
                    self.foco = PanelFoco::Peticion;
                }
                PanelFoco::Peticion => match self.tab_req {
                    TabPeticion::Auth => self.abrir_modal_auth(),
                    TabPeticion::Body => {
                        if let Some(p) = self.peticion_actual_mut() {
                            if p.body_tipo == TipoBody::Ninguno {
                                p.body_tipo = TipoBody::Json;
                            }
                        }
                        self.modo = Modo::EditarBody;
                    }
                    TabPeticion::Params | TabPeticion::Headers => {
                        let tab = self.tab_req;
                        let idx = self.sel_kv;
                        let existente = self.peticion_actual().and_then(|p| {
                            let l = match tab {
                                TabPeticion::Params => &p.params,
                                TabPeticion::Headers => &p.headers,
                                _ => return None,
                            };
                            l.get(idx).cloned()
                        });
                        if let Some(kv) = existente {
                            self.input_a = kv.clave;
                            self.input_b = kv.valor;
                            self.campo_modal = 1;
                            self.editando_indice = Some(idx);
                        } else {
                            self.input_a.clear();
                            self.input_b.clear();
                            self.campo_modal = 0;
                            self.editando_indice = None;
                        }
                        self.modo = Modo::ModalNuevoKV;
                    }
                },
                PanelFoco::Respuesta => self.enviar_peticion_actual(),
            },
            KeyCode::Down | KeyCode::Char('j') => self.mover_abajo(1),
            KeyCode::Up | KeyCode::Char('k') => self.mover_arriba(1),
            KeyCode::PageDown => self.mover_abajo(12),
            KeyCode::PageUp => self.mover_arriba(12),
            KeyCode::Home | KeyCode::Char('g') if self.foco == PanelFoco::Respuesta => {
                self.scroll_res = 0;
            }
            _ => {}
        }
    }

    fn mover_abajo(&mut self, n: usize) {
        match self.foco {
            PanelFoco::Colecciones => {
                if !self.mostrar_historial {
                    let vis = self.peticiones_visibles();
                    if !vis.is_empty() {
                        let pos = vis.iter().position(|&i| i == self.sel_peticion).unwrap_or(0);
                        let nueva_pos = (pos + n).min(vis.len() - 1);
                        let nuevo_id = vis[nueva_pos];
                        if nuevo_id != self.sel_peticion {
                            self.sel_peticion = nuevo_id;
                            self.sincronizar_actual();
                        }
                    }
                }
            }
            PanelFoco::Peticion => {
                let len = self.len_kv_actual();
                if len > 0 {
                    self.sel_kv = (self.sel_kv + n).min(len - 1);
                } else if self.tab_req == TabPeticion::Body {
                    self.ed_scroll = self.ed_scroll.saturating_add(n);
                }
            }
            PanelFoco::Respuesta => {
                self.scroll_res = self.scroll_res.saturating_add(n);
            }
        }
    }

    fn mover_arriba(&mut self, n: usize) {
        match self.foco {
            PanelFoco::Colecciones => {
                if !self.mostrar_historial {
                    let vis = self.peticiones_visibles();
                    if !vis.is_empty() {
                        let pos = vis.iter().position(|&i| i == self.sel_peticion).unwrap_or(0);
                        let nueva_pos = pos.saturating_sub(n);
                        let nuevo_id = vis[nueva_pos];
                        if nuevo_id != self.sel_peticion {
                            self.sel_peticion = nuevo_id;
                            self.sincronizar_actual();
                        }
                    }
                }
            }
            PanelFoco::Peticion => {
                if self.len_kv_actual() > 0 {
                    self.sel_kv = self.sel_kv.saturating_sub(n);
                } else if self.tab_req == TabPeticion::Body {
                    self.ed_scroll = self.ed_scroll.saturating_sub(n);
                }
            }
            PanelFoco::Respuesta => {
                self.scroll_res = self.scroll_res.saturating_sub(n);
            }
        }
    }

    fn len_kv_actual(&self) -> usize {
        let Some(p) = self.peticion_actual() else {
            return 0;
        };
        match self.tab_req {
            TabPeticion::Params => p.params.len(),
            TabPeticion::Headers => p.headers.len(),
            _ => 0,
        }
    }

    fn alternar_kv_actual(&mut self) {
        let idx = self.sel_kv;
        let tab = self.tab_req;
        if let Some(p) = self.peticion_actual_mut() {
            let lista = match tab {
                TabPeticion::Params => &mut p.params,
                TabPeticion::Headers => &mut p.headers,
                _ => return,
            };
            if let Some(kv) = lista.get_mut(idx) {
                kv.activo = !kv.activo;
                self.persistir_actual();
            }
        }
    }

    fn eliminar_kv_actual(&mut self) {
        let idx = self.sel_kv;
        let tab = self.tab_req;
        let mut nueva_len: Option<usize> = None;
        if let Some(p) = self.peticion_actual_mut() {
            let lista = match tab {
                TabPeticion::Params => &mut p.params,
                TabPeticion::Headers => &mut p.headers,
                _ => return,
            };
            if idx < lista.len() {
                lista.remove(idx);
                nueva_len = Some(lista.len());
            }
        }
        if let Some(len) = nueva_len {
            if self.sel_kv >= len && len > 0 {
                self.sel_kv = len - 1;
            }
            self.persistir_actual();
            self.toast("Fila eliminada");
        }
    }

    fn abrir_modal_auth(&mut self) {
        let Some(auth) = self.peticion_actual().map(|p| p.auth.clone()) else {
            return;
        };
        match auth {
            AuthConfig::Ninguna => {
                self.toast("Pulsa [a] para elegir Bearer, Basic o API Key");
                return;
            }
            AuthConfig::Bearer { token } => {
                self.input_a = token;
                self.input_b.clear();
            }
            AuthConfig::Basic { usuario, clave } => {
                self.input_a = usuario;
                self.input_b = clave;
            }
            AuthConfig::ApiKey { clave, valor, .. } => {
                self.input_a = clave;
                self.input_b = valor;
            }
        }
        self.campo_modal = 0;
        self.modo = Modo::ModalAuth;
    }

    fn tecla_editar_url(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                if let Some(p) = self.peticion_actual() {
                    self.url_buf = p.url.clone();
                }
                self.modo = Modo::Normal;
            }
            KeyCode::Enter => {
                let nueva = self.url_buf.trim().to_string();
                if let Some(p) = self.peticion_actual_mut() {
                    p.url = nueva;
                }
                self.persistir_actual();
                self.modo = Modo::Normal;
                if key.modifiers.contains(KeyModifiers::CONTROL) {
                    self.enviar_peticion_actual();
                } else {
                    self.toast("URL actualizada · pulsa [s] o F5 para enviar");
                }
            }
            KeyCode::Backspace => {
                self.url_buf.pop();
            }
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.url_buf.clear();
            }
            KeyCode::Char(c) => self.url_buf.push(c),
            _ => {}
        }
    }

    fn tecla_editar_body(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl {
            match key.code {
                KeyCode::Char('b') => {
                    self.volcar_ed_a_peticion();
                    self.formatear_body_json();
                }
                KeyCode::Char('s') => {
                    self.volcar_ed_a_peticion();
                    self.persistir_actual();
                    self.toast("Body guardado");
                }
                KeyCode::Char('e') => {
                    self.volcar_ed_a_peticion();
                    self.modo = Modo::Normal;
                    self.abrir_body_editor = true;
                }
                _ => {}
            }
            return;
        }
        match key.code {
            KeyCode::Esc => {
                self.volcar_ed_a_peticion();
                self.persistir_actual();
                self.modo = Modo::Normal;
                self.toast("Body guardado");
            }
            KeyCode::Enter => {
                let cur = self.ed_lineas[self.ed_linea].clone();
                let chars: Vec<char> = cur.chars().collect();
                let col = self.ed_col.min(chars.len());
                let izq: String = chars[..col].iter().collect();
                let der: String = chars[col..].iter().collect();
                let indent: String = izq.chars().take_while(|c| *c == ' ').collect();
                let extra = if izq.trim_end().ends_with('{') || izq.trim_end().ends_with('[') {
                    "  "
                } else {
                    ""
                };
                self.ed_lineas[self.ed_linea] = izq;
                self.ed_linea += 1;
                let nueva = format!("{indent}{extra}{der}");
                self.ed_col = indent.len() + extra.len();
                self.ed_lineas.insert(self.ed_linea, nueva);
            }
            KeyCode::Backspace => {
                if self.ed_col > 0 {
                    let mut chars: Vec<char> = self.ed_lineas[self.ed_linea].chars().collect();
                    let col = self.ed_col.min(chars.len());
                    if col > 0 {
                        chars.remove(col - 1);
                        self.ed_lineas[self.ed_linea] = chars.into_iter().collect();
                        self.ed_col = col - 1;
                    }
                } else if self.ed_linea > 0 {
                    let resto = self.ed_lineas.remove(self.ed_linea);
                    self.ed_linea -= 1;
                    self.ed_col = self.ed_lineas[self.ed_linea].chars().count();
                    self.ed_lineas[self.ed_linea].push_str(&resto);
                }
            }
            KeyCode::Up => {
                self.ed_linea = self.ed_linea.saturating_sub(1);
                let l = self.ed_lineas[self.ed_linea].chars().count();
                self.ed_col = self.ed_col.min(l);
            }
            KeyCode::Down => {
                if self.ed_linea + 1 < self.ed_lineas.len() {
                    self.ed_linea += 1;
                    let l = self.ed_lineas[self.ed_linea].chars().count();
                    self.ed_col = self.ed_col.min(l);
                }
            }
            KeyCode::Left => self.ed_col = self.ed_col.saturating_sub(1),
            KeyCode::Right => {
                let l = self.ed_lineas[self.ed_linea].chars().count();
                if self.ed_col < l {
                    self.ed_col += 1;
                }
            }
            KeyCode::Tab => {
                let mut chars: Vec<char> = self.ed_lineas[self.ed_linea].chars().collect();
                let col = self.ed_col.min(chars.len());
                chars.insert(col, ' ');
                chars.insert(col, ' ');
                self.ed_lineas[self.ed_linea] = chars.into_iter().collect();
                self.ed_col = col + 2;
            }
            KeyCode::Char(c) => {
                let mut chars: Vec<char> = self.ed_lineas[self.ed_linea].chars().collect();
                let col = self.ed_col.min(chars.len());
                chars.insert(col, c);
                self.ed_lineas[self.ed_linea] = chars.into_iter().collect();
                self.ed_col = col + 1;
            }
            _ => {}
        }
    }

    fn volcar_ed_a_peticion(&mut self) {
        let cuerpo = self.ed_lineas.join("\n");
        if let Some(p) = self.peticion_actual_mut() {
            p.body = cuerpo;
        }
    }

    pub fn formatear_body_json(&mut self) {
        if let Some(p) = self.peticion_actual_mut() {
            match serde_json::from_str::<serde_json::Value>(&p.body) {
                Ok(v) => {
                    if let Ok(pretty) = serde_json::to_string_pretty(&v) {
                        p.body = pretty.clone();
                        self.ed_lineas = pretty.lines().map(|s| s.to_string()).collect();
                        self.ed_linea = self.ed_linea.min(self.ed_lineas.len().saturating_sub(1));
                        self.persistir_actual();
                        self.toast("JSON formateado ✔");
                    }
                }
                Err(e) => self.toast(format!("JSON inválido: {e}")),
            }
        }
    }

    fn tecla_buscar_res(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.busqueda_res.clear();
                self.modo = Modo::Normal;
            }
            KeyCode::Enter => self.modo = Modo::Normal,
            KeyCode::Backspace => {
                self.busqueda_res.pop();
            }
            KeyCode::Char(c) => self.busqueda_res.push(c),
            _ => {}
        }
    }

    fn tecla_modal_nueva(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.modo = Modo::Normal,
            KeyCode::Tab | KeyCode::Down | KeyCode::Up => {
                self.campo_modal = 1 - self.campo_modal;
            }
            KeyCode::Enter => {
                let nom = self.input_a.trim().to_string();
                let col = self.input_b.trim().to_string();
                if !nom.is_empty() {
                    let proy = self.proyecto_actual().to_string();
                    let nueva = Peticion {
                        id: format!("req_{}", ahora_unix()),
                        nombre: nom,
                        proyecto: proy,
                        coleccion: if col.is_empty() { "00 - General".into() } else { col },
                        metodo: Metodo::Get,
                        url: "{{baseUrl}}/".into(),
                        params: Vec::new(),
                        headers: vec![ParKV {
                            clave: "Accept".into(),
                            valor: "application/json".into(),
                            activo: true,
                        }],
                        auth: AuthConfig::Ninguna,
                        body_tipo: TipoBody::Ninguno,
                        body: String::new(),
                        descripcion: String::new(),
                        orden: 999,
                        archivo: None,
                    };
                    if !self.es_demo {
                        let _ = guardar_peticion(&self.raiz, &nueva);
                    }
                    self.peticiones.push(nueva);
                    self.sel_peticion = self.peticiones.len() - 1;
                    self.sincronizar_actual();
                    self.toast("Petición creada");
                }
                self.modo = Modo::Normal;
            }
            KeyCode::Backspace => {
                if self.campo_modal == 0 {
                    self.input_a.pop();
                } else {
                    self.input_b.pop();
                }
            }
            KeyCode::Char(c) => {
                if self.campo_modal == 0 {
                    self.input_a.push(c);
                } else {
                    self.input_b.push(c);
                }
            }
            _ => {}
        }
    }

    fn tecla_modal_renombrar(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.modo = Modo::Normal,
            KeyCode::Enter => {
                let nom = self.input_a.trim().to_string();
                if !nom.is_empty() {
                    if let Some(anterior) = self.peticion_actual().cloned() {
                        if !self.es_demo {
                            let _ = eliminar_peticion(&self.raiz, &anterior);
                        }
                    }
                    if let Some(p) = self.peticion_actual_mut() {
                        p.nombre = nom;
                    }
                    self.persistir_actual();
                    self.toast("Petición renombrada");
                }
                self.modo = Modo::Normal;
            }
            KeyCode::Backspace => {
                self.input_a.pop();
            }
            KeyCode::Char(c) => self.input_a.push(c),
            _ => {}
        }
    }

    fn tecla_modal_kv(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('u') {
            if self.campo_modal == 0 {
                self.input_a.clear();
            } else {
                self.input_b.clear();
            }
            return;
        }
        match key.code {
            KeyCode::Esc => self.modo = Modo::Normal,
            KeyCode::Tab | KeyCode::Down | KeyCode::Up => {
                self.campo_modal = 1 - self.campo_modal;
            }
            KeyCode::Enter => {
                let k = self.input_a.trim().to_string();
                let v = self.input_b.clone();
                if !k.is_empty() {
                    let tab = self.tab_req;
                    let edit_idx = self.editando_indice;
                    if let Some(p) = self.peticion_actual_mut() {
                        let lista = match tab {
                            TabPeticion::Params => &mut p.params,
                            TabPeticion::Headers => &mut p.headers,
                            _ => return,
                        };
                        if let Some(idx) = edit_idx {
                            if let Some(kv) = lista.get_mut(idx) {
                                kv.clave = k;
                                kv.valor = v;
                            }
                        } else {
                            lista.push(ParKV {
                                clave: k,
                                valor: v,
                                activo: true,
                            });
                        }
                    }
                    self.persistir_actual();
                    self.toast(if edit_idx.is_some() { "Actualizado" } else { "Añadido" });
                }
                self.editando_indice = None;
                self.modo = Modo::Normal;
            }
            KeyCode::Backspace => {
                if self.campo_modal == 0 {
                    self.input_a.pop();
                } else {
                    self.input_b.pop();
                }
            }
            KeyCode::Char(c) => {
                if self.campo_modal == 0 {
                    self.input_a.push(c);
                } else {
                    self.input_b.push(c);
                }
            }
            _ => {}
        }
    }

    fn tecla_modal_auth(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.modo = Modo::Normal,
            KeyCode::Tab | KeyCode::Down | KeyCode::Up => {
                self.campo_modal = 1 - self.campo_modal;
            }
            KeyCode::Enter => {
                let a = self.input_a.clone();
                let b = self.input_b.clone();
                if let Some(p) = self.peticion_actual_mut() {
                    match &mut p.auth {
                        AuthConfig::Bearer { token } => *token = a,
                        AuthConfig::Basic { usuario, clave } => {
                            *usuario = a;
                            *clave = b;
                        }
                        AuthConfig::ApiKey { clave, valor, .. } => {
                            *clave = a;
                            *valor = b;
                        }
                        AuthConfig::Ninguna => {}
                    }
                }
                self.persistir_actual();
                self.modo = Modo::Normal;
                self.toast("Autenticación actualizada");
            }
            KeyCode::Backspace => {
                if self.campo_modal == 0 {
                    self.input_a.pop();
                } else {
                    self.input_b.pop();
                }
            }
            KeyCode::Char(c) => {
                if self.campo_modal == 0 {
                    self.input_a.push(c);
                } else {
                    self.input_b.push(c);
                }
            }
            _ => {}
        }
    }

    fn tecla_modal_entornos(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.modo = Modo::Normal,
            KeyCode::Left | KeyCode::Char('h') => {
                if !self.config.entornos.is_empty() {
                    self.config.entorno_activo = if self.config.entorno_activo == 0 {
                        self.config.entornos.len() - 1
                    } else {
                        self.config.entorno_activo - 1
                    };
                    self.sel_entorno_var = 0;
                    if !self.es_demo {
                        self.config.guardar();
                    }
                }
            }
            KeyCode::Right | KeyCode::Tab | KeyCode::Char('l') => {
                if !self.config.entornos.is_empty() {
                    self.config.entorno_activo =
                        (self.config.entorno_activo + 1) % self.config.entornos.len();
                    self.sel_entorno_var = 0;
                    if !self.es_demo {
                        self.config.guardar();
                    }
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                let n = self.entorno_actual().map(|e| e.variables.len()).unwrap_or(0);
                if n > 0 {
                    self.sel_entorno_var = (self.sel_entorno_var + 1).min(n - 1);
                }
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.sel_entorno_var = self.sel_entorno_var.saturating_sub(1);
            }
            KeyCode::PageDown => {
                let n = self.entorno_actual().map(|e| e.variables.len()).unwrap_or(0);
                if n > 0 {
                    self.sel_entorno_var = (self.sel_entorno_var + 10).min(n - 1);
                }
            }
            KeyCode::PageUp => {
                self.sel_entorno_var = self.sel_entorno_var.saturating_sub(10);
            }
            KeyCode::Char(' ') => {
                let idx = self.sel_entorno_var;
                let e_idx = self.config.entorno_activo;
                if let Some(env) = self.config.entornos.get_mut(e_idx) {
                    if let Some(v) = env.variables.get_mut(idx) {
                        v.activo = !v.activo;
                        if !self.es_demo {
                            self.config.guardar();
                        }
                    }
                }
            }
            KeyCode::Enter | KeyCode::Char('e') => {
                let idx = self.sel_entorno_var;
                let var = self
                    .entorno_actual()
                    .and_then(|e| e.variables.get(idx))
                    .cloned();
                if let Some(v) = var {
                    self.input_a = v.clave;
                    self.input_b = v.valor;
                    self.campo_modal = 1; // cursor directo en el valor
                    self.editando_indice = Some(idx);
                    self.modo = Modo::ModalEditarVar;
                } else {
                    self.input_a.clear();
                    self.input_b.clear();
                    self.campo_modal = 0;
                    self.editando_indice = None;
                    self.modo = Modo::ModalEditarVar;
                }
            }
            KeyCode::Char('a') => {
                self.input_a.clear();
                self.input_b.clear();
                self.campo_modal = 0;
                self.editando_indice = None;
                self.modo = Modo::ModalEditarVar;
            }
            KeyCode::Char('d') => {
                let idx = self.sel_entorno_var;
                let e_idx = self.config.entorno_activo;
                let mut nueva_len = None;
                if let Some(env) = self.config.entornos.get_mut(e_idx) {
                    if idx < env.variables.len() {
                        env.variables.remove(idx);
                        nueva_len = Some(env.variables.len());
                    }
                }
                if let Some(len) = nueva_len {
                    if self.sel_entorno_var >= len && len > 0 {
                        self.sel_entorno_var = len - 1;
                    }
                    if !self.es_demo {
                        self.config.guardar();
                    }
                    self.toast("Variable eliminada");
                }
            }
            KeyCode::Char('n') => {
                self.input_a.clear();
                self.modo = Modo::ModalNuevoEntorno;
            }
            KeyCode::Char('D') => {
                if self.config.entornos.len() > 1 {
                    let nom = self.config.entornos.remove(self.config.entorno_activo).nombre;
                    if self.config.entorno_activo >= self.config.entornos.len() {
                        self.config.entorno_activo = self.config.entornos.len() - 1;
                    }
                    self.sel_entorno_var = 0;
                    if !self.es_demo {
                        self.config.guardar();
                    }
                    self.toast(format!("Entorno '{nom}' eliminado"));
                } else {
                    self.toast("Debe quedar al menos un entorno");
                }
            }
            _ => {}
        }
    }

    fn tecla_modal_editar_var(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('u') {
            if self.campo_modal == 0 {
                self.input_a.clear();
            } else {
                self.input_b.clear();
            }
            return;
        }
        match key.code {
            KeyCode::Esc => {
                self.editando_indice = None;
                self.modo = Modo::ModalEntornos;
            }
            KeyCode::Tab | KeyCode::Down | KeyCode::Up => {
                self.campo_modal = 1 - self.campo_modal;
            }
            KeyCode::Enter => {
                let k = self
                    .input_a
                    .trim()
                    .trim_start_matches("{{")
                    .trim_end_matches("}}")
                    .trim()
                    .to_string();
                let v = self.input_b.clone();
                if !k.is_empty() {
                    let e_idx = self.config.entorno_activo;
                    let edit_idx = self.editando_indice;
                    if let Some(env) = self.config.entornos.get_mut(e_idx) {
                        if let Some(idx) = edit_idx {
                            if let Some(var) = env.variables.get_mut(idx) {
                                var.clave = k.clone();
                                var.valor = v;
                            }
                        } else {
                            env.variables.push(ParKV {
                                clave: k.clone(),
                                valor: v,
                                activo: true,
                            });
                            self.sel_entorno_var = env.variables.len() - 1;
                        }
                    }
                    if !self.es_demo {
                        self.config.guardar();
                    }
                    self.toast(format!("{{{{{k}}}}} guardada ✔"));
                }
                self.editando_indice = None;
                self.modo = Modo::ModalEntornos;
            }
            KeyCode::Backspace => {
                if self.campo_modal == 0 {
                    self.input_a.pop();
                } else {
                    self.input_b.pop();
                }
            }
            KeyCode::Char(c) => {
                if self.campo_modal == 0 {
                    self.input_a.push(c);
                } else {
                    self.input_b.push(c);
                }
            }
            _ => {}
        }
    }

    fn tecla_modal_nuevo_entorno(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.modo = Modo::ModalEntornos,
            KeyCode::Enter => {
                let nom = self.input_a.trim().to_string();
                if !nom.is_empty() {
                    self.config.entornos.push(Entorno {
                        nombre: nom.clone(),
                        variables: vec![ParKV {
                            clave: "base_url".into(),
                            valor: "http://localhost:3000".into(),
                            activo: true,
                        }],
                    });
                    self.config.entorno_activo = self.config.entornos.len() - 1;
                    self.sel_entorno_var = 0;
                    if !self.es_demo {
                        self.config.guardar();
                    }
                    self.toast(format!("Entorno '{nom}' creado"));
                }
                self.modo = Modo::ModalEntornos;
            }
            KeyCode::Backspace => {
                self.input_a.pop();
            }
            KeyCode::Char(c) => self.input_a.push(c),
            _ => {}
        }
    }

    fn tecla_modal_proyectos(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.modo = Modo::Normal,
            KeyCode::Down | KeyCode::Char('j') => {
                if !self.proyectos.is_empty() {
                    self.sel_proyecto_modal =
                        (self.sel_proyecto_modal + 1).min(self.proyectos.len() - 1);
                }
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.sel_proyecto_modal = self.sel_proyecto_modal.saturating_sub(1);
            }
            KeyCode::Enter => {
                let idx = self.sel_proyecto_modal;
                self.seleccionar_proyecto(idx);
                self.modo = Modo::Normal;
                self.toast(format!("Proyecto: {}", self.proyecto_actual()));
            }
            KeyCode::Char('n') => {
                self.input_a.clear();
                self.modo = Modo::ModalNuevoProyecto;
            }
            _ => {}
        }
    }

    fn tecla_modal_nuevo_proyecto(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.modo = Modo::ModalProyectos,
            KeyCode::Enter => {
                let nom = self.input_a.trim().to_string();
                if !nom.is_empty() {
                    if self.es_demo {
                        self.proyectos.push(nom.clone());
                        let p = Peticion {
                            id: format!("demo_{}", ahora_unix()),
                            nombre: "Health Check".into(),
                            proyecto: nom.clone(),
                            coleccion: "00 - General".into(),
                            metodo: Metodo::Get,
                            url: "{{baseUrl}}/health".into(),
                            params: Vec::new(),
                            headers: Vec::new(),
                            auth: AuthConfig::Ninguna,
                            body_tipo: TipoBody::Ninguno,
                            body: String::new(),
                            descripcion: String::new(),
                            orden: 1,
                            archivo: None,
                        };
                        self.peticiones.push(p);
                        self.seleccionar_proyecto(self.proyectos.len() - 1);
                        self.toast(format!("Proyecto '{nom}' creado"));
                    } else {
                        match crear_proyecto(&self.raiz, &nom) {
                            Ok((proy, pet, env)) => {
                                if !self.proyectos.iter().any(|x| x == &proy) {
                                    self.proyectos.push(proy.clone());
                                }
                                if !self
                                    .config
                                    .entornos
                                    .iter()
                                    .any(|e| e.nombre.eq_ignore_ascii_case(&env.nombre))
                                {
                                    self.config.entornos.push(env);
                                    self.config.guardar();
                                }
                                self.peticiones.push(pet);
                                let pos = self
                                    .proyectos
                                    .iter()
                                    .position(|x| x == &proy)
                                    .unwrap_or(0);
                                self.seleccionar_proyecto(pos);
                                self.toast(format!("Proyecto '{proy}' creado en disco ✔"));
                            }
                            Err(e) => self.toast(e),
                        }
                    }
                }
                self.modo = Modo::Normal;
            }
            KeyCode::Backspace => {
                self.input_a.pop();
            }
            KeyCode::Char(c) => self.input_a.push(c),
            _ => {}
        }
    }

    fn tecla_modal_curl(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.modo = Modo::Normal,
            KeyCode::Enter => {
                let proy = self.proyecto_actual().to_string();
                let col = self
                    .peticion_actual()
                    .map(|p| p.coleccion.clone())
                    .unwrap_or_else(|| "Importadas".into());
                match importar_curl(&self.input_a, &proy, &col) {
                    Ok(pet) => {
                        if !self.es_demo {
                            let _ = guardar_peticion(&self.raiz, &pet);
                        }
                        self.peticiones.push(pet);
                        self.sel_peticion = self.peticiones.len() - 1;
                        self.sincronizar_actual();
                        self.toast("Petición importada desde cURL ✔");
                    }
                    Err(e) => self.toast(e),
                }
                self.modo = Modo::Normal;
            }
            KeyCode::Backspace => {
                self.input_a.pop();
            }
            KeyCode::Char(c) => self.input_a.push(c),
            _ => {}
        }
    }

    fn duplicar_peticion(&mut self) {
        if let Some(mut copia) = self.peticion_actual().cloned() {
            copia.id = format!("req_{}", ahora_unix());
            copia.nombre = format!("{} (copia)", copia.nombre);
            if !self.es_demo {
                let _ = guardar_peticion(&self.raiz, &copia);
            }
            self.peticiones.push(copia);
            self.sel_peticion = self.peticiones.len() - 1;
            self.sincronizar_actual();
            self.toast("Petición duplicada");
        }
    }

    fn eliminar_peticion_actual(&mut self) {
        if self.peticiones.len() <= 1 {
            self.toast("Debe quedar al menos una petición");
            return;
        }
        let pet = self.peticiones.remove(self.sel_peticion);
        if !self.es_demo {
            let _ = eliminar_peticion(&self.raiz, &pet);
        }
        if self.sel_peticion >= self.peticiones.len() {
            self.sel_peticion = self.peticiones.len() - 1;
        }
        self.sincronizar_actual();
        self.toast(format!("Enviada a la Papelera: {}", pet.nombre));
    }

    pub fn copiar_respuesta(&mut self) {
        let Some(r) = &self.respuesta else {
            self.toast("Aún no hay respuesta para copiar");
            return;
        };
        let texto = if !r.cuerpo.is_empty() {
            r.cuerpo.clone()
        } else {
            r.error.clone().unwrap_or_default()
        };
        match copiar_al_portapapeles(&texto) {
            Ok(_) => self.toast("Respuesta copiada al portapapeles"),
            Err(e) => self.toast(e),
        }
    }

    pub fn copiar_curl(&mut self) {
        let Some(p) = self.peticion_actual() else {
            return;
        };
        let curl = generar_curl(p, self.entorno_actual());
        match copiar_al_portapapeles(&curl) {
            Ok(_) => self.toast("Comando cURL copiado al portapapeles"),
            Err(e) => self.toast(e),
        }
    }

    pub fn manejar_raton(&mut self, ev: MouseEvent) {
        if self.modo != Modo::Normal {
            return;
        }
        let (x, y) = (ev.column, ev.row);
        match ev.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if contiene(self.hit_proyecto, x, y) {
                    self.sel_proyecto_modal = self.proyecto_activo;
                    self.modo = Modo::ModalProyectos;
                    return;
                }
                if contiene(self.hit_entorno, x, y) {
                    self.sel_entorno_var = 0;
                    self.modo = Modo::ModalEntornos;
                    return;
                }
                if contiene(self.hit_metodo, x, y) {
                    if let Some(p) = self.peticion_actual_mut() {
                        p.metodo = p.metodo.siguiente();
                        self.persistir_actual();
                    }
                    return;
                }
                if contiene(self.hit_enviar, x, y) {
                    self.enviar_peticion_actual();
                    return;
                }
                if contiene(self.hit_url, x, y) {
                    self.modo = Modo::EditarUrl;
                    return;
                }
                for (r, clave) in &self.hits_carpetas {
                    if contiene(*r, x, y) {
                        self.foco = PanelFoco::Colecciones;
                        if !self.carpetas_colapsadas.remove(clave) {
                            self.carpetas_colapsadas.insert(clave.clone());
                        }
                        return;
                    }
                }
                for h in &self.hits_sidebar {
                    if contiene(h.rect, x, y) {
                        self.foco = PanelFoco::Colecciones;
                        if !self.mostrar_historial && h.id < self.peticiones.len() {
                            self.sel_peticion = h.id;
                            self.sincronizar_actual();
                        }
                        return;
                    }
                }
                for (r, tab) in &self.hits_tab_req {
                    if contiene(*r, x, y) {
                        self.foco = PanelFoco::Peticion;
                        self.tab_req = *tab;
                        self.sel_kv = 0;
                        return;
                    }
                }
                for (r, tab) in &self.hits_tab_res {
                    if contiene(*r, x, y) {
                        self.foco = PanelFoco::Respuesta;
                        self.tab_res = *tab;
                        self.scroll_res = 0;
                        return;
                    }
                }
                if contiene(self.area_sidebar, x, y) {
                    self.foco = PanelFoco::Colecciones;
                } else if contiene(self.area_peticion, x, y) {
                    self.foco = PanelFoco::Peticion;
                } else if contiene(self.area_respuesta, x, y) {
                    self.foco = PanelFoco::Respuesta;
                }
            }
            MouseEventKind::Down(MouseButton::Right) => {
                self.copiar_respuesta();
            }
            MouseEventKind::ScrollDown => {
                if contiene(self.area_respuesta, x, y) {
                    self.scroll_res = self.scroll_res.saturating_add(3);
                } else if contiene(self.area_sidebar, x, y) {
                    self.foco = PanelFoco::Colecciones;
                    self.mover_abajo(1);
                }
            }
            MouseEventKind::ScrollUp => {
                if contiene(self.area_respuesta, x, y) {
                    self.scroll_res = self.scroll_res.saturating_sub(3);
                } else if contiene(self.area_sidebar, x, y) {
                    self.foco = PanelFoco::Colecciones;
                    self.mover_arriba(1);
                }
            }
            _ => {}
        }
    }
}

fn contiene(r: Rect, x: u16, y: u16) -> bool {
    r.width > 0 && r.height > 0 && x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height
}

fn entornos_demo() -> Vec<Entorno> {
    vec![
        Entorno {
            nombre: "Desarrollo".into(),
            variables: vec![
                ParKV { clave: "base_url".into(), valor: "https://api.soyresponsable.dev/v1".into(), activo: true },
                ParKV { clave: "token".into(), valor: "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9...".into(), activo: true },
                ParKV { clave: "org_id".into(), valor: "org_01J9K7M2".into(), activo: true },
            ],
        },
        Entorno {
            nombre: "Producción".into(),
            variables: vec![
                ParKV { clave: "base_url".into(), valor: "https://api.soyresponsable.com/v1".into(), activo: true },
                ParKV { clave: "token".into(), valor: "prod_live_98234".into(), activo: true },
            ],
        },
    ]
}

fn peticiones_demo() -> Vec<Peticion> {
    vec![
        Peticion {
            id: "demo_1".into(),
            nombre: "Listar proyectos".into(),
            proyecto: "SoyResponsable".into(),
            coleccion: "01 - Proyectos".into(),
            metodo: Metodo::Get,
            url: "{{base_url}}/projects".into(),
            params: vec![
                ParKV { clave: "status".into(), valor: "active".into(), activo: true },
                ParKV { clave: "limit".into(), valor: "20".into(), activo: true },
                ParKV { clave: "include_archived".into(), valor: "false".into(), activo: false },
            ],
            headers: vec![
                ParKV { clave: "Accept".into(), valor: "application/json".into(), activo: true },
                ParKV { clave: "X-Org-Id".into(), valor: "{{org_id}}".into(), activo: true },
            ],
            auth: AuthConfig::Bearer { token: "{{token}}".into() },
            body_tipo: TipoBody::Ninguno,
            body: String::new(),
            descripcion: "Obtiene los proyectos activos de la organización".into(),
            orden: 1,
            archivo: None,
        },
        Peticion {
            id: "demo_2".into(),
            nombre: "Crear tarea".into(),
            proyecto: "SoyResponsable".into(),
            coleccion: "01 - Proyectos".into(),
            metodo: Metodo::Post,
            url: "{{base_url}}/projects/42/tasks".into(),
            params: Vec::new(),
            headers: vec![
                ParKV { clave: "Content-Type".into(), valor: "application/json".into(), activo: true },
                ParKV { clave: "X-Org-Id".into(), valor: "{{org_id}}".into(), activo: true },
            ],
            auth: AuthConfig::Bearer { token: "{{token}}".into() },
            body_tipo: TipoBody::Json,
            body: "{\n  \"title\": \"Publicar termi-api y termi-db\",\n  \"priority\": \"high\",\n  \"tags\": [\"rust\", \"tui\", \"release\"],\n  \"estimated_hours\": 4,\n  \"completed\": false\n}".into(),
            descripcion: "Crea una nueva tarea con cuerpo JSON".into(),
            orden: 2,
            archivo: None,
        },
        Peticion {
            id: "demo_3".into(),
            nombre: "Actualizar perfil".into(),
            proyecto: "SoyResponsable".into(),
            coleccion: "02 - Usuarios".into(),
            metodo: Metodo::Patch,
            url: "{{base_url}}/users/me".into(),
            params: Vec::new(),
            headers: vec![ParKV { clave: "Content-Type".into(), valor: "application/json".into(), activo: true }],
            auth: AuthConfig::Bearer { token: "{{token}}".into() },
            body_tipo: TipoBody::Json,
            body: "{\n  \"timezone\": \"America/Caracas\",\n  \"notifications\": true\n}".into(),
            descripcion: String::new(),
            orden: 3,
            archivo: None,
        },
        Peticion {
            id: "demo_4".into(),
            nombre: "Eliminar webhook".into(),
            proyecto: "SoyResponsable".into(),
            coleccion: "02 - Usuarios".into(),
            metodo: Metodo::Delete,
            url: "{{base_url}}/webhooks/wh_991".into(),
            params: Vec::new(),
            headers: Vec::new(),
            auth: AuthConfig::Bearer { token: "{{token}}".into() },
            body_tipo: TipoBody::Ninguno,
            body: String::new(),
            descripcion: String::new(),
            orden: 4,
            archivo: None,
        },
        Peticion {
            id: "demo_5".into(),
            nombre: "Repositorios usuario".into(),
            proyecto: "GitHub API".into(),
            coleccion: "01 - Repos".into(),
            metodo: Metodo::Get,
            url: "https://api.github.com/users/marcelopcx/repos".into(),
            params: vec![ParKV { clave: "sort".into(), valor: "updated".into(), activo: true }],
            headers: vec![ParKV { clave: "Accept".into(), valor: "application/vnd.github+json".into(), activo: true }],
            auth: AuthConfig::Ninguna,
            body_tipo: TipoBody::Ninguno,
            body: String::new(),
            descripcion: String::new(),
            orden: 5,
            archivo: None,
        },
    ]
}

fn respuesta_demo() -> RespuestaHttp {
    let cuerpo = r#"{
  "ok": true,
  "total": 3,
  "page": 1,
  "data": [
    {
      "id": "prj_01",
      "name": "Suite termi-*",
      "status": "active",
      "apps": 6,
      "written_in": "Rust + ratatui",
      "public": true
    },
    {
      "id": "prj_02",
      "name": "Soy Responsable API",
      "status": "active",
      "version": "2.4.0",
      "latency_p95_ms": 42,
      "deprecated": null
    }
  ]
}"#
    .to_string();
    let bytes = cuerpo.len();
    RespuestaHttp {
        status: 200,
        status_texto: "OK".into(),
        duracion_ms: 84,
        bytes,
        headers: vec![
            ("cache-control".into(), "private, max-age=60".into()),
            ("content-type".into(), "application/json; charset=utf-8".into()),
            ("x-ratelimit-limit".into(), "1000".into()),
            ("x-ratelimit-remaining".into(), "994".into()),
            ("x-request-id".into(), "req_01J9K8T2W4".into()),
        ],
        cuerpo,
        es_json: true,
        url_final: "https://api.soyresponsable.dev/v1/projects?status=active&limit=20".into(),
        error: None,
    }
}

fn historial_demo() -> Vec<RegistroHistorial> {
    vec![
        RegistroHistorial {
            hora: "20:32:14".into(),
            metodo: Metodo::Get,
            url: "https://api.soyresponsable.dev/v1/projects?status=active".into(),
            status: 200,
            duracion_ms: 84,
        },
        RegistroHistorial {
            hora: "20:28:05".into(),
            metodo: Metodo::Post,
            url: "https://api.soyresponsable.dev/v1/projects/42/tasks".into(),
            status: 201,
            duracion_ms: 132,
        },
        RegistroHistorial {
            hora: "20:21:49".into(),
            metodo: Metodo::Delete,
            url: "https://api.soyresponsable.dev/v1/webhooks/wh_991".into(),
            status: 204,
            duracion_ms: 61,
        },
    ]
}
