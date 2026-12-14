use ratatui::style::Color;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tema {
    ApiDark,
    CatppuccinMocha,
    TokyoNight,
    GruvboxDark,
    Nord,
}

impl Tema {
    pub fn siguiente(self) -> Self {
        match self {
            Self::ApiDark => Self::CatppuccinMocha,
            Self::CatppuccinMocha => Self::TokyoNight,
            Self::TokyoNight => Self::GruvboxDark,
            Self::GruvboxDark => Self::Nord,
            Self::Nord => Self::ApiDark,
        }
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Self::ApiDark => "API Dark",
            Self::CatppuccinMocha => "Catppuccin",
            Self::TokyoNight => "Tokyo Night",
            Self::GruvboxDark => "Gruvbox",
            Self::Nord => "Nord",
        }
    }

    pub fn paleta(self) -> Paleta {
        match self {
            Self::ApiDark => Paleta {
                canvas: Color::Rgb(15, 19, 26),
                sidebar: Color::Rgb(19, 24, 33),
                panel: Color::Rgb(26, 33, 45),
                sel: Color::Rgb(37, 48, 66),
                borde: Color::Rgb(46, 58, 76),
                borde_activo: Color::Rgb(255, 138, 76),
                texto: Color::Rgb(233, 238, 246),
                tenue: Color::Rgb(136, 150, 171),
                acento: Color::Rgb(255, 138, 76),
                acento_oscuro: Color::Rgb(17, 22, 30),
                azul: Color::Rgb(96, 165, 250),
                exito: Color::Rgb(74, 222, 128),
                aviso: Color::Rgb(251, 191, 36),
                peligro: Color::Rgb(248, 113, 113),
                morado: Color::Rgb(192, 132, 252),
                codigo_bg: Color::Rgb(22, 28, 39),
            },
            Self::CatppuccinMocha => Paleta {
                canvas: Color::Rgb(30, 30, 46),
                sidebar: Color::Rgb(24, 24, 37),
                panel: Color::Rgb(36, 36, 54),
                sel: Color::Rgb(49, 50, 68),
                borde: Color::Rgb(69, 71, 90),
                borde_activo: Color::Rgb(250, 179, 135),
                texto: Color::Rgb(205, 214, 244),
                tenue: Color::Rgb(147, 153, 178),
                acento: Color::Rgb(250, 179, 135),
                acento_oscuro: Color::Rgb(24, 24, 37),
                azul: Color::Rgb(137, 180, 250),
                exito: Color::Rgb(166, 227, 161),
                aviso: Color::Rgb(249, 226, 175),
                peligro: Color::Rgb(243, 139, 168),
                morado: Color::Rgb(203, 166, 247),
                codigo_bg: Color::Rgb(24, 24, 37),
            },
            Self::TokyoNight => Paleta {
                canvas: Color::Rgb(26, 27, 38),
                sidebar: Color::Rgb(22, 22, 30),
                panel: Color::Rgb(36, 40, 59),
                sel: Color::Rgb(49, 56, 86),
                borde: Color::Rgb(65, 72, 104),
                borde_activo: Color::Rgb(255, 158, 100),
                texto: Color::Rgb(192, 202, 245),
                tenue: Color::Rgb(120, 128, 168),
                acento: Color::Rgb(255, 158, 100),
                acento_oscuro: Color::Rgb(22, 22, 30),
                azul: Color::Rgb(122, 162, 247),
                exito: Color::Rgb(115, 218, 202),
                aviso: Color::Rgb(224, 175, 104),
                peligro: Color::Rgb(247, 118, 142),
                morado: Color::Rgb(187, 154, 247),
                codigo_bg: Color::Rgb(22, 22, 30),
            },
            Self::GruvboxDark => Paleta {
                canvas: Color::Rgb(29, 32, 33),
                sidebar: Color::Rgb(40, 40, 40),
                panel: Color::Rgb(50, 48, 47),
                sel: Color::Rgb(69, 64, 61),
                borde: Color::Rgb(80, 73, 69),
                borde_activo: Color::Rgb(254, 128, 25),
                texto: Color::Rgb(235, 219, 178),
                tenue: Color::Rgb(168, 153, 132),
                acento: Color::Rgb(254, 128, 25),
                acento_oscuro: Color::Rgb(29, 32, 33),
                azul: Color::Rgb(131, 165, 152),
                exito: Color::Rgb(184, 187, 38),
                aviso: Color::Rgb(250, 189, 47),
                peligro: Color::Rgb(251, 73, 52),
                morado: Color::Rgb(211, 134, 155),
                codigo_bg: Color::Rgb(36, 36, 36),
            },
            Self::Nord => Paleta {
                canvas: Color::Rgb(46, 52, 64),
                sidebar: Color::Rgb(38, 44, 54),
                panel: Color::Rgb(59, 66, 82),
                sel: Color::Rgb(67, 76, 94),
                borde: Color::Rgb(76, 86, 106),
                borde_activo: Color::Rgb(208, 135, 112),
                texto: Color::Rgb(236, 239, 244),
                tenue: Color::Rgb(148, 160, 180),
                acento: Color::Rgb(208, 135, 112),
                acento_oscuro: Color::Rgb(38, 44, 54),
                azul: Color::Rgb(136, 192, 208),
                exito: Color::Rgb(163, 190, 140),
                aviso: Color::Rgb(235, 203, 139),
                peligro: Color::Rgb(191, 97, 106),
                morado: Color::Rgb(180, 142, 173),
                codigo_bg: Color::Rgb(38, 44, 54),
            },
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct Paleta {
    pub canvas: Color,
    pub sidebar: Color,
    pub panel: Color,
    pub sel: Color,
    pub borde: Color,
    pub borde_activo: Color,
    pub texto: Color,
    pub tenue: Color,
    pub acento: Color,
    pub acento_oscuro: Color,
    pub azul: Color,
    pub exito: Color,
    pub aviso: Color,
    pub peligro: Color,
    pub morado: Color,
    pub codigo_bg: Color,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Metodo {
    Get,
    Post,
    Put,
    Patch,
    Delete,
    Head,
    Options,
}

impl Metodo {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
            Self::Head => "HEAD",
            Self::Options => "OPTIONS",
        }
    }

    pub fn corto(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PAT",
            Self::Delete => "DEL",
            Self::Head => "HEAD",
            Self::Options => "OPT",
        }
    }

    pub fn siguiente(self) -> Self {
        match self {
            Self::Get => Self::Post,
            Self::Post => Self::Put,
            Self::Put => Self::Patch,
            Self::Patch => Self::Delete,
            Self::Delete => Self::Head,
            Self::Head => Self::Options,
            Self::Options => Self::Get,
        }
    }

    pub fn desde_str(s: &str) -> Self {
        match s.trim().to_uppercase().as_str() {
            "POST" => Self::Post,
            "PUT" => Self::Put,
            "PATCH" => Self::Patch,
            "DELETE" | "DEL" => Self::Delete,
            "HEAD" => Self::Head,
            "OPTIONS" => Self::Options,
            _ => Self::Get,
        }
    }

    pub fn color(self, p: &Paleta) -> Color {
        match self {
            Self::Get => p.exito,
            Self::Post => p.aviso,
            Self::Put => p.azul,
            Self::Patch => p.morado,
            Self::Delete => p.peligro,
            Self::Head | Self::Options => p.tenue,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParKV {
    pub clave: String,
    pub valor: String,
    #[serde(default = "default_true")]
    pub activo: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum AuthConfig {
    Ninguna,
    Bearer { token: String },
    Basic { usuario: String, clave: String },
    ApiKey { clave: String, valor: String, en_header: bool },
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self::Ninguna
    }
}

impl AuthConfig {
    pub fn etiqueta(&self) -> &'static str {
        match self {
            Self::Ninguna => "Sin autenticación",
            Self::Bearer { .. } => "Bearer Token",
            Self::Basic { .. } => "Basic Auth",
            Self::ApiKey { .. } => "API Key",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoBody {
    Ninguno,
    Json,
    Texto,
    Form,
}

impl TipoBody {
    pub fn nombre(self) -> &'static str {
        match self {
            Self::Ninguno => "Ninguno",
            Self::Json => "JSON",
            Self::Texto => "Texto",
            Self::Form => "Form URL-Encoded",
        }
    }

    pub fn siguiente(self) -> Self {
        match self {
            Self::Ninguno => Self::Json,
            Self::Json => Self::Texto,
            Self::Texto => Self::Form,
            Self::Form => Self::Ninguno,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Peticion {
    pub id: String,
    pub nombre: String,
    #[serde(default)]
    pub proyecto: String,
    pub coleccion: String,
    pub metodo: Metodo,
    pub url: String,
    #[serde(default)]
    pub params: Vec<ParKV>,
    #[serde(default)]
    pub headers: Vec<ParKV>,
    #[serde(default)]
    pub auth: AuthConfig,
    #[serde(default = "default_body_tipo")]
    pub body_tipo: TipoBody,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub descripcion: String,
    #[serde(default)]
    pub orden: u32,
    #[serde(skip)]
    pub archivo: Option<PathBuf>,
}

fn default_body_tipo() -> TipoBody {
    TipoBody::Ninguno
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entorno {
    pub nombre: String,
    pub variables: Vec<ParKV>,
}

#[derive(Debug, Clone)]
pub struct RespuestaHttp {
    pub status: u16,
    pub status_texto: String,
    pub duracion_ms: u64,
    pub bytes: usize,
    pub headers: Vec<(String, String)>,
    pub cuerpo: String,
    pub es_json: bool,
    pub url_final: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RegistroHistorial {
    pub hora: String,
    pub metodo: Metodo,
    pub url: String,
    pub status: u16,
    pub duracion_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelFoco {
    Colecciones,
    Peticion,
    Respuesta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabPeticion {
    Params,
    Headers,
    Auth,
    Body,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabRespuesta {
    Cuerpo,
    Headers,
    Curl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modo {
    Normal,
    EditarUrl,
    EditarBody,
    ModalNuevaPeticion,
    ModalRenombrar,
    ModalNuevoKV,
    ModalAuth,
    ModalEntornos,
    ModalEditarVar,
    ModalNuevoEntorno,
    ModalProyectos,
    ModalNuevoProyecto,
    ModalImportCurl,
    BuscarRespuesta,
    Ayuda,
}

pub fn config_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".config").join("termi-api")
}

pub fn coleccion_dir_defecto() -> PathBuf {
    if let Ok(d) = std::env::var("TERMI_API_DIR") {
        if !d.trim().is_empty() {
            return PathBuf::from(d);
        }
    }
    let shared = PathBuf::from("/Users/Shared/Developer/Endpoints");
    if shared.is_dir() {
        return shared;
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    let dev_ep = PathBuf::from(&home).join("Documents/Developer/Endpoints");
    if dev_ep.is_dir() {
        return dev_ep;
    }
    PathBuf::from(home).join("apis")
}

pub fn ahora_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn hora_actual() -> String {
    let out = Command::new("date").arg("+%H:%M:%S").output().ok();
    if let Some(o) = out {
        let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
        if !s.is_empty() {
            return s;
        }
    }
    "--:--:--".into()
}

pub fn formato_tamano(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

pub fn cmd(prog: &str) -> Command {
    let mut c = Command::new(prog);
    let path_actual = std::env::var("PATH").unwrap_or_default();
    let home = std::env::var("HOME").unwrap_or_default();
    let extra = format!("{home}/.local/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin");
    c.env("PATH", format!("{extra}:{path_actual}"));
    c.stdin(Stdio::null());
    c
}
