mod matting;

use axum::{
    body::Bytes,
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::post,
    Router,
};
use std::io::Write;

use matting::perform_matting;

#[tokio::main]
async fn main() {
    dotenv::dotenv().ok();

    // use -p args to specify the port if needed, e.g. `cargo run -- -p 8080`
    let port = std::env::args()
        .skip_while(|arg| arg != "-p")
        .nth(1)
        .unwrap_or_else(|| "8080".to_string());

    let app = Router::new().route("/", post(handle_matting));

    let listener = tokio::net::TcpListener::bind(format!("127.0.0.1:{}", port))
        .await
        .expect(&format!("failed to bind to 127.0.0.1:{}", port));

    eprintln!(
        "image-matting-server listening on http://127.0.0.1:{}",
        port
    );

    axum::serve(listener, app).await.expect("server error");
}

fn validate_basic_auth(headers: &HeaderMap) -> Result<(), (StatusCode, &'static str)> {
    println!("Received request with headers: {:?}", headers);
    let auth_header = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .ok_or((StatusCode::UNAUTHORIZED, "Missing Authorization header"))?;

    let encoded = auth_header
        .strip_prefix("Bearer ")
        .ok_or((StatusCode::UNAUTHORIZED, "Invalid Authorization scheme"))?;

    let env_key = std::env::var("AUTH_KEY").unwrap_or_else(|_| "".into());
    if encoded != env_key {
        return Err((StatusCode::UNAUTHORIZED, "Invalid credentials"));
    }

    Ok(())
}

async fn handle_matting(headers: HeaderMap, body: Bytes) -> impl IntoResponse {
    if let Err(resp) = validate_basic_auth(&headers) {
        return resp.into_response();
    }

    if body.is_empty() {
        return (StatusCode::BAD_REQUEST, "Empty body").into_response();
    }

    let tmp_dir = tempfile::tempdir().unwrap();
    let input_path = tmp_dir.path().join("input");
    let output_path = tmp_dir.path().join("output.png");

    if let Err(e) = std::fs::File::create(&input_path).and_then(|mut f| f.write_all(&body)) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to write temp input: {}", e),
        )
            .into_response();
    }

    let input_str = input_path.to_string_lossy().to_string();
    let output_str = output_path.to_string_lossy().to_string();

    let result = tokio::task::spawn_blocking(move || perform_matting(&input_str, &output_str))
        .await
        .unwrap_or(Err(matting::MattingError::Unknown(-999)));

    match result {
        Ok(out_path) => match std::fs::read(&out_path) {
            Ok(png_bytes) => (
                StatusCode::OK,
                [(axum::http::header::CONTENT_TYPE, "image/png")],
                png_bytes,
            )
                .into_response(),
            Err(e) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to read output PNG: {}", e),
            )
                .into_response(),
        },
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}
