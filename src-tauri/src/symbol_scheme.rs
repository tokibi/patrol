//! SF Symbols for the WebView. The custom URI scheme `patrol-symbol` returns a system symbol as a PNG.
//! The app does not bundle the images (SF Symbols license), so every UI icon comes from here.
//!
//! `patrol-symbol://localhost/<name>?size=13&weight=medium&scale=2`
//! - `name`: the name of the SF Symbol (`tray.full` and so on). A name that does not exist gives 404
//! - `size`: the font size (pt). Default 13, 1 to 128
//! - `weight`: `ultralight` `thin` `light` `regular` `medium` `semibold` `bold` `heavy` `black`. Default regular
//! - `scale`: the pixel density (1 to 3). Default 2. The PNG's pixel count is the symbol size (pt) times this value
//!
//! It returns a black PNG with alpha, and the UI uses `mask-image` to tint it with the text color (`currentColor`).
//! The rendered result is kept in memory to avoid rendering the same request again (symbols are small, and few combinations are requested).
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use tauri::http::{header, Request, Response, StatusCode};

#[cfg(target_os = "macos")]
use crate::appkit_symbol;

/// The URI scheme name (if you set the CSP in `tauri.conf.json`, allow this scheme)
pub const SCHEME: &str = "patrol-symbol";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SymbolWeight {
    UltraLight,
    Thin,
    Light,
    Regular,
    Medium,
    Semibold,
    Bold,
    Heavy,
    Black,
}

impl SymbolWeight {
    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "ultralight" => Self::UltraLight,
            "thin" => Self::Thin,
            "light" => Self::Light,
            "regular" => Self::Regular,
            "medium" => Self::Medium,
            "semibold" => Self::Semibold,
            "bold" => Self::Bold,
            "heavy" => Self::Heavy,
            "black" => Self::Black,
            _ => return None,
        })
    }
}

/// The symbol that a request points to. It is also the cache key
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct SymbolRequest {
    name: String,
    /// The pt value. It cannot be compared as an f64, so it is kept as a bit pattern
    size_bits: u64,
    weight: SymbolWeight,
    scale: u32,
}

// Only the macOS rendering (`appkit_symbol`) and the tests call `size`.
// In builds other than macOS, excluding tests, it would warn about unused code, so the allowance is limited to those two
#[cfg(any(target_os = "macos", test))]
impl SymbolRequest {
    fn size(&self) -> f64 {
        f64::from_bits(self.size_bits)
    }
}

const DEFAULT_SIZE: f64 = 13.0;
const DEFAULT_SCALE: u32 = 2;

/// Parses the URI. An invalid request returns the reason (it becomes a 400). Whether the name exists is not decided here
fn parse(path: &str, query: Option<&str>) -> Result<SymbolRequest, String> {
    let name = path.trim_start_matches('/');
    // An SF Symbol name has only lowercase letters, digits, `.` and `_`. Anything else is not passed to the system
    let valid_name = !name.is_empty()
        && name.len() <= 100
        && name.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'_')
        });
    if !valid_name {
        return Err(format!("シンボル名が不正: {name:?}"));
    }

    let mut size = DEFAULT_SIZE;
    let mut weight = SymbolWeight::Regular;
    let mut scale = DEFAULT_SCALE;
    for pair in query
        .unwrap_or_default()
        .split('&')
        .filter(|pair| !pair.is_empty())
    {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        match key {
            "size" => {
                size = value
                    .parse::<f64>()
                    .ok()
                    .filter(|size| (1.0..=128.0).contains(size))
                    .ok_or_else(|| format!("size は1〜128: {value:?}"))?;
            }
            "weight" => {
                weight = SymbolWeight::parse(value)
                    .ok_or_else(|| format!("weight が不正: {value:?}"))?;
            }
            "scale" => {
                scale = value
                    .parse::<u32>()
                    .ok()
                    .filter(|scale| (1..=3).contains(scale))
                    .ok_or_else(|| format!("scale は1〜3: {value:?}"))?;
            }
            _ => return Err(format!("未知のパラメータ: {key:?}")),
        }
    }
    Ok(SymbolRequest {
        name: name.to_owned(),
        size_bits: size.to_bits(),
        weight,
        scale,
    })
}

/// The cache of rendered results. It also remembers names that do not exist (`None`), so the same query does not call the system again
#[derive(Default)]
pub struct SymbolCache {
    entries: Mutex<HashMap<SymbolRequest, Option<Arc<Vec<u8>>>>>,
}

impl SymbolCache {
    fn get_or_render(
        &self,
        request: &SymbolRequest,
        render: impl FnOnce(&SymbolRequest) -> Option<Vec<u8>>,
    ) -> Option<Arc<Vec<u8>>> {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        entries
            .entry(request.clone())
            .or_insert_with(|| render(request).map(Arc::new))
            .clone()
    }
}

#[cfg(target_os = "macos")]
fn render(request: &SymbolRequest) -> Option<Vec<u8>> {
    appkit_symbol::render_png(&request.name, request.size(), request.weight, request.scale)
}

/// There are no SF Symbols outside macOS, so every name is treated as nonexistent
#[cfg(not(target_os = "macos"))]
fn render(_request: &SymbolRequest) -> Option<Vec<u8>> {
    None
}

/// The scheme handler. It is passed to `tauri::Builder::register_uri_scheme_protocol`
pub fn respond(cache: &SymbolCache, request: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    respond_with(cache, request, render)
}

fn respond_with(
    cache: &SymbolCache,
    request: &Request<Vec<u8>>,
    render: impl FnOnce(&SymbolRequest) -> Option<Vec<u8>>,
) -> Response<Cow<'static, [u8]>> {
    let uri = request.uri();
    let parsed = parse(&percent_decode(uri.path()), uri.query());
    let symbol = match parsed {
        Ok(symbol) => symbol,
        Err(reason) => return text(StatusCode::BAD_REQUEST, &reason),
    };
    match cache.get_or_render(&symbol, render) {
        Some(png) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "image/png")
            .header(header::CACHE_CONTROL, "max-age=31536000, immutable")
            // `mask-image` is fetched in CORS mode, so loading from the page's origin is allowed
            .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
            .body(Cow::Owned(png.as_ref().clone()))
            .unwrap_or_else(|_| text(StatusCode::INTERNAL_SERVER_ERROR, "response")),
        None => text(StatusCode::NOT_FOUND, "unknown symbol"),
    }
}

fn text(status: StatusCode, message: &str) -> Response<Cow<'static, [u8]>> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(Cow::Owned(message.as_bytes().to_vec()))
        .expect("固定のヘッダーだけのレスポンス")
}

/// Decodes `%XX` in the path. Symbol names do not use such characters, so a malformed sequence is left as it is and rejected by the name validation
fn percent_decode(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = bytes
            .get(index + 1..index + 3)
            .and_then(|pair| std::str::from_utf8(pair).ok())
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());
        match (bytes[index], hex) {
            (b'%', Some(byte)) => {
                decoded.push(byte);
                index += 3;
            }
            (byte, _) => {
                decoded.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    fn request(uri: &str) -> Request<Vec<u8>> {
        Request::builder().uri(uri).body(Vec::new()).unwrap()
    }

    #[test]
    fn parse_reads_the_name_and_the_parameters() {
        let parsed = parse("/tray.full", Some("size=13&weight=medium&scale=2")).unwrap();
        assert_eq!(parsed.name, "tray.full");
        assert_eq!(parsed.size(), 13.0);
        assert_eq!(parsed.weight, SymbolWeight::Medium);
        assert_eq!(parsed.scale, 2);
    }

    #[test]
    fn parse_fills_in_the_defaults() {
        let parsed = parse("/eye", None).unwrap();
        assert_eq!(parsed.size(), 13.0);
        assert_eq!(parsed.weight, SymbolWeight::Regular);
        assert_eq!(parsed.scale, 2);
        assert_eq!(parse("/eye", Some("")).unwrap(), parsed);
    }

    #[test]
    fn parse_rejects_what_it_cannot_serve() {
        for (path, query) in [
            ("/", None),
            ("/Tray", None),
            ("/a/b", None),
            ("/../etc", None),
            ("/tray full", None),
            ("/tray", Some("size=0")),
            ("/tray", Some("size=129")),
            ("/tray", Some("size=big")),
            ("/tray", Some("size=NaN")),
            ("/tray", Some("weight=bolder")),
            ("/tray", Some("scale=0")),
            ("/tray", Some("scale=4")),
            ("/tray", Some("color=red")),
        ] {
            assert!(parse(path, query).is_err(), "{path} {query:?}");
        }
    }

    #[test]
    fn a_rendered_symbol_is_served_as_png_with_cors_and_cache_headers() {
        let cache = SymbolCache::default();
        let response = respond_with(
            &cache,
            &request("patrol-symbol://localhost/tray.full?size=13"),
            |_| Some(vec![1, 2, 3]),
        );

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "image/png");
        assert_eq!(response.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN], "*");
        assert!(response.headers()[header::CACHE_CONTROL]
            .to_str()
            .unwrap()
            .contains("immutable"));
        assert_eq!(response.body().as_ref(), [1, 2, 3]);
    }

    #[test]
    fn an_unknown_symbol_is_404_and_a_bad_request_is_400() {
        let cache = SymbolCache::default();
        let unknown = respond_with(
            &cache,
            &request("patrol-symbol://localhost/no.such.symbol"),
            |_| None,
        );
        assert_eq!(unknown.status(), StatusCode::NOT_FOUND);

        let bad = respond_with(
            &cache,
            &request("patrol-symbol://localhost/tray?scale=9"),
            |_| panic!("不正な指定は描画しない"),
        );
        assert_eq!(bad.status(), StatusCode::BAD_REQUEST);
    }

    #[test]
    fn the_same_request_is_rendered_once_including_unknown_names() {
        let cache = SymbolCache::default();
        let renders = Cell::new(0);
        let uri = "patrol-symbol://localhost/tray?weight=bold";
        for _ in 0..3 {
            respond_with(&cache, &request(uri), |_| {
                renders.set(renders.get() + 1);
                Some(vec![7])
            });
        }
        assert_eq!(renders.get(), 1);

        for _ in 0..3 {
            respond_with(&cache, &request("patrol-symbol://localhost/nope"), |_| {
                renders.set(renders.get() + 1);
                None
            });
        }
        assert_eq!(renders.get(), 2);

        // A different request is a different rendering
        respond_with(
            &cache,
            &request("patrol-symbol://localhost/tray?weight=thin"),
            |_| {
                renders.set(renders.get() + 1);
                Some(vec![8])
            },
        );
        assert_eq!(renders.get(), 3);
    }

    #[test]
    fn percent_encoded_names_are_decoded_before_validation() {
        assert_eq!(percent_decode("/tray%2Efull"), "/tray.full");
        assert_eq!(percent_decode("/a%2Fb"), "/a/b");
        assert_eq!(percent_decode("/100%"), "/100%");
        let cache = SymbolCache::default();
        let response = respond_with(&cache, &request("patrol-symbol://localhost/a%2Fb"), |_| {
            Some(vec![1])
        });
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    #[cfg(target_os = "macos")]
    mod macos {
        use super::*;

        /// The width and height of the PNG (IHDR)
        fn dimensions(png: &[u8]) -> (u32, u32) {
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
            let read = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
            (read(16), read(20))
        }

        #[test]
        fn the_system_renders_a_known_symbol_to_a_png_that_scales_with_the_density() {
            let one =
                appkit_symbol::render_png("tray.full", 13.0, SymbolWeight::Medium, 1).unwrap();
            let two =
                appkit_symbol::render_png("tray.full", 13.0, SymbolWeight::Medium, 2).unwrap();
            let (w1, h1) = dimensions(&one);
            let (w2, h2) = dimensions(&two);
            assert!(w1 > 8 && h1 > 8, "{w1}x{h1}");
            assert!(w2 >= w1 * 2 - 1 && w2 <= w1 * 2 + 1, "{w1} -> {w2}");
            assert!(h2 >= h1 * 2 - 1 && h2 <= h1 * 2 + 1, "{h1} -> {h2}");
        }

        #[test]
        fn the_system_has_no_image_for_an_unknown_name() {
            assert!(appkit_symbol::render_png(
                "no.such.symbol.at.all",
                13.0,
                SymbolWeight::Regular,
                2
            )
            .is_none());
        }
    }
}
