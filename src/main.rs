use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use hyper::{
    Body, Client, Request, Response, Server,
    service::{make_service_fn, service_fn},
};

/// Una regla de ruteo.
/// Si (host + path_prefix) matchean,
/// se elige un backend por round-robin.
struct Route {
    host: String,
    path_prefix: String,
    backends: Vec<String>,
    cursor: Arc<AtomicUsize>,
}

/// Router que contiene todas las rutas.
/// Se clona barato porque solo clona el Arc.
#[derive(Clone)]
struct Router {
    routes: Arc<Vec<Route>>,
}

impl Router {
    /// Resuelve qué backend usar para un request.
    fn resolve(&self, req: &Request<Body>) -> Option<String> {
        let host = req
            .headers()
            .get("host")
            .and_then(|v| v.to_str().ok())?;

        let path = req.uri().path();

        for route in self.routes.iter() {
            if host == route.host && path.starts_with(&route.path_prefix) {
                let idx = route.cursor.fetch_add(1, Ordering::Relaxed);
                let backend = &route.backends[idx % route.backends.len()];
                return Some(backend.clone());
            }
        }

        None
    }
}

#[tokio::main]
async fn main() {
    let addr: SocketAddr = "0.0.0.0:3080".parse().unwrap();

    // Cliente HTTP reutilizable (internamente usa Arc)
    let client = Client::new();

    // Router con múltiples backends por ruta
    let router = Router {
        routes: Arc::new(vec![
            Route {
                host: "api.local".into(),
                path_prefix: "/auth".into(),
                backends: vec![
                    "http://127.0.0.1:9090".into(),
                    "http://127.0.0.1:9091".into(),
                ],
                cursor: Arc::new(AtomicUsize::new(0)),
            },
            Route {
                host: "api.local".into(),
                path_prefix: "/".into(),
                backends: vec![
                    "http://127.0.0.1:8080".into(),
                    "http://127.0.0.1:8081".into(),
                ],
                cursor: Arc::new(AtomicUsize::new(0)),
            },
        ]),
    };

    let make_service = make_service_fn(move |_| {
        let client = client.clone();
        let router = router.clone();

        async move {
            Ok::<_, Infallible>(service_fn(move |req| {
                proxy(req, client.clone(), router.clone())
            }))
        }
    });

    println!("Listening on http://{}", addr);

    Server::bind(&addr)
        .serve(make_service)
        .await
        .unwrap();
}

/// Función principal de proxy.
/// Loguea, resuelve backend y forwardea la request.
async fn proxy(
    req: Request<Body>,
    client: Client<hyper::client::HttpConnector>,
    router: Router,
) -> Result<Response<Body>, Infallible> {

    let host = req
        .headers()
        .get("host")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("<no-host>");

    let path = req.uri().path();

    println!("[IN ] {} {}{}", req.method(), host, path);

    let backend = match router.resolve(&req) {
        Some(b) => b,
        None => {
            println!("[ERR] no route for {}{}", host, path);
            return Ok(Response::builder()
                .status(404)
                .body(Body::from("No route found"))
                .unwrap());
        }
    };

    let uri = format!(
        "{}{}",
        backend,
        req.uri()
            .path_and_query()
            .map(|pq| pq.as_str())
            .unwrap_or("/")
    );

    println!("[OUT] -> {}", uri);

    let mut new_req = Request::builder()
        .method(req.method())
        .uri(&uri);

    // Copiamos headers excepto Host
    for (k, v) in req.headers() {
        if k.as_str().eq_ignore_ascii_case("host") {
            continue;
        }
        new_req = new_req.header(k, v);
    }

    // Seteamos Host correcto para el backend
    new_req = new_req.header(
        "host",
        backend
            .trim_start_matches("http://")
            .trim_start_matches("https://"),
    );

    let new_req = new_req.body(req.into_body()).unwrap();

    match client.request(new_req).await {
        Ok(resp) => Ok(resp),
        Err(err) => {
            println!("[ERR] proxy error: {}", err);
            Ok(Response::builder()
                .status(502)
                .body(Body::from("Bad Gateway"))
                .unwrap())
        }
    }
}