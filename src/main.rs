use anyhow::Context;
use lambda_http::{
    Body, Error as LambdaError, Request, Response,
    http::{Method, StatusCode},
    run, service_fn,
};
use serde_json::{Value, json};
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::{env, time::Duration};
use tracing::{error, info};
use uuid::Uuid;

#[tokio::main]
async fn main() -> Result<(), LambdaError> {
    let _ = dotenvy::dotenv();

    let json_logs = env::var("APP_LOG_JSON").unwrap_or_else(|_| "false".into()) == "true";
    let env_filter = env::var("RUS_LOG").unwrap_or_else(|_| "info,sqlx=warn".into());

    let fmt = tracing_subscriber::fmt().with_env_filter(env_filter);
    if json_logs {
        fmt.json().init();
    } else {
        fmt.with_ansi(true).init();
    }

    let database_url = env::var("DATABASE_URL").context(
        "DATABASE_URL is required (e.g. postgres://user:pass@host:5432/db?sslmode=require)",
    )?;
    let pool = PgPoolOptions::new()
        .max_connections(
            env::var("DB_MAX_CONNS")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(5),
        )
        .acquire_timeout(Duration::from_secs(10))
        .connect(&database_url)
        .await
        .context("Failed to connect to Postgres")?;

    println!("PG CoNnected!");

    run(service_fn(move |event| handler(event, pool.clone()))).await
}

async fn handler(req: Request, pool: PgPool) -> Result<Response<Body>, LambdaError> {
    // health-check
    if req.method() == Method::GET && req.uri().path() == "/health" {
        return Ok(Response::builder().status(200).body("ok".into()).unwrap());
    }

    let headers_json = {
        let mut map = serde_json::Map::new();
        for (k, v) in req.headers().iter() {
            if let Ok(val) = v.to_str() {
                map.insert(k.as_str().to_string(), Value::String(val.to_string()));
            }
        }
        Value::Object(map)
    };

    let client_ip = req
        .headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(",").next())
        .map(|s| s.trim().to_string());

    let body_json: Value = match req.body() {
        Body::Empty => Value::Null,
        Body::Text(s) => serde_json::from_str(s).unwrap_or_else(|_| Value::String(s.clone())),
        Body::Binary(b) => {
            let s = String::from_utf8_lossy(b);
            serde_json::from_str(&s).unwrap_or_else(|_| Value::String(s.to_string()))
        }
    };

    let token_value = extract_bearer(&req);

    let (token_id, is_valid) = match &token_value {
        Some(tok) => verify_token(&pool, tok).await?,
        None => (None, false),
    };

    if let Err(e) = log_attempt(
        &pool,
        token_value,
        token_id,
        is_valid,
        body_json.clone(),
        headers_json,
        client_ip,
    )
    .await
    {
        error!(error = ?e, "Failed to log auth attempt");
    }

    if !is_valid {
        let resp = Response::builder()
            .status(StatusCode::UNAUTHORIZED)
            .header("WWW-Authenticate", "Bearer")
            .header("Content-Type", "application/json")
            .body(Body::Text(json!({"error": "Unauthorized"}).to_string()))
            .unwrap();
        return Ok(resp);
    }

    let resp = Response::builder()
        .status(StatusCode::OK)
        .header("Content-type", "application/json")
        .body(Body::Text(
            json!({
                "status": "ok",
                "received": body_json
            })
            .to_string(),
        ))
        .unwrap();

    info!("Authorized request");
    Ok(resp)
}

fn extract_bearer(req: &Request) -> Option<String> {
    let h = req
        .headers()
        .get("Authorization")?
        .to_str()
        .ok()?
        .trim()
        .to_string();
    if let Some(rest) = h.strip_prefix("Bearer ") {
        Some(rest.trim().to_string())
    } else {
        None
    }
}

async fn verify_token(pool: &PgPool, token: &str) -> Result<(Option<Uuid>, bool), anyhow::Error> {
    let row: Option<(Uuid,)> = sqlx::query_as(
        r#"
        SELECT id
        FROM token
        WHERE value = $1
            AND is_active = TRUE
            AND (expires_at IS NULL OR expires_at > now())
        "#,
    )
    .bind(token)
    .fetch_optional(pool)
    .await?;

    Ok((row.map(|v| v.0), row.is_some()))
}

async fn log_attempt(
    pool: &PgPool,
    token_value: Option<String>,
    token_id: Option<Uuid>,
    is_valid: bool,
    body_json: Value,
    headers_json: Value,
    client_ip: Option<String>,
) -> Result<(), anyhow::Error> {
    sqlx::query(
        r#"
        INSERT INTO auth_attempt (token_value, token_id, is_valid, request_body, request_headers, client_ip)
        VALUES ($1, $2, $3, $4, $5, $6::inet)
        "#,
    )
    .bind(token_value)
    .bind(token_id)
    .bind(is_valid)
    .bind(body_json)
    .bind(headers_json)
    .bind(client_ip)
    .execute(pool)
    .await?;
    Ok(())
}
