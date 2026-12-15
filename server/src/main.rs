use axum::{body::Bytes, extract::{Path, State, DefaultBodyLimit}, http::{header, HeaderValue, Method, StatusCode}, routing::{get, post}, Json, Router, response::IntoResponse};
use hmac::{Hmac, Mac};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, value::RawValue, Value};
use sha2::{Digest, Sha256};
use sqlx::{sqlite::SqlitePoolOptions, SqlitePool};
use std::{collections::HashMap, env, net::SocketAddr, sync::Arc, time::{SystemTime, UNIX_EPOCH}};
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use tracing::{error, info};
use uuid::Uuid;

#[derive(Clone)]
struct AppState { db: SqlitePool, http: Client, config: Arc<Config> }
struct Config {
    paymongo_secret: String, paymongo_webhook_secret: String, paypal_client_id: String, paypal_client_secret: String,
    paypal_base: String, paypal_webhook_id: String, public_url: String, plugin_token: String, admin_token: String,
    initial_user: String, initial_pass: String, initial_gmail: String,
}
#[derive(Serialize)]
struct Product { id: String, name: String, description: String, price: f64, currency: String, category: String, image: Option<String> }
#[derive(Deserialize)]
struct CheckoutRequest { payment_method: String, items: Vec<CartItem>, player_name: String }
#[derive(Deserialize)]
struct CartItem { product_id: String, quantity: i64 }
#[derive(Serialize)]
struct CheckoutResponse { order_id: String, checkout_url: String, provider: String }
#[derive(Deserialize)]
struct PaypalCaptureRequest { order_id: String }
#[derive(Deserialize)]
struct AdminLogin { username: String, password: String }
#[derive(Deserialize)]
struct ProductInput { name: String, description: String, price: f64, category: String, image: Option<String> }
#[derive(Deserialize)]
struct ImageInput { image: String }
#[derive(Deserialize)]
struct BrandingInput { logo: String }
#[derive(Serialize)]
struct ApiError { error: String }

fn fail(status: StatusCode, message: impl Into<String>) -> (StatusCode, Json<ApiError>) {
    (status, Json(ApiError { error: message.into() }))
}

async fn health() -> Json<Value> { Json(json!({"status":"ok","service":"twilight-store-api"})) }

async fn products(State(state): State<AppState>) -> Result<Json<Vec<Product>>, (StatusCode, Json<ApiError>)> {
    let rows = sqlx::query_as::<_, (String,String,String,i64,String,String,Option<String>)>(
        "SELECT id,name,description,price_minor,currency,category,image FROM products WHERE active=1 ORDER BY created_at DESC"
    ).fetch_all(&state.db).await.map_err(|e| fail(StatusCode::INTERNAL_SERVER_ERROR,e.to_string()))?;
    Ok(Json(rows.into_iter().map(|(id,name,description,minor,currency,category,image)| Product {
        id,name,description,price:minor as f64/100.0,currency,category,image
    }).collect()))
}


fn cookie_value(headers:&axum::http::HeaderMap,name:&str)->Option<String>{
    headers.get(header::COOKIE)?.to_str().ok()?.split(';').find_map(|part|{
        let (key,value)=part.trim().split_once('=')?;
        (key==name).then(||value.to_string())
    })
}

async fn authorize_admin(state:&AppState,headers:&axum::http::HeaderMap)->bool {
    if !state.config.admin_token.is_empty() {
        let supplied=headers.get(header::AUTHORIZATION).and_then(|v|v.to_str().ok()).unwrap_or("");
        if supplied==format!("Bearer {}",state.config.admin_token){return true;}
    }
    let Some(token)=cookie_value(headers,"twilight_admin") else{return false;};
    let digest=hex::encode(Sha256::digest(token.as_bytes()));
    let now=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
    sqlx::query_scalar::<_,i64>("SELECT COUNT(*) FROM admin_sessions WHERE token_hash=? AND expires_at>?")
        .bind(digest).bind(now).fetch_one(&state.db).await.unwrap_or(0)>0
}

async fn admin_login(State(state):State<AppState>,headers:axum::http::HeaderMap,Json(input):Json<AdminLogin>)
    -> Result<impl IntoResponse,(StatusCode,Json<ApiError>)> {
    let username=input.username.trim();
    let valid_user=username==state.config.initial_user || username==state.config.initial_gmail;
    if !valid_user || input.password!=state.config.initial_pass {
        return Err(fail(StatusCode::UNAUTHORIZED,"Invalid username or password"));
    }
    let token=Uuid::new_v4().simple().to_string();
    let digest=hex::encode(Sha256::digest(token.as_bytes()));
    let now=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
    sqlx::query("INSERT INTO admin_sessions(token_hash,expires_at) VALUES(?,?)")
        .bind(digest).bind(now+43200).execute(&state.db).await
        .map_err(|e|fail(StatusCode::INTERNAL_SERVER_ERROR,e.to_string()))?;
    let forwarded_https=headers.get("x-forwarded-proto").and_then(|v|v.to_str().ok())
        .map(|v|v.split(',').next().unwrap_or("").trim().eq_ignore_ascii_case("https")).unwrap_or(false);
    let origin_https=headers.get(header::ORIGIN).and_then(|v|v.to_str().ok()).map(|v|v.starts_with("https://")).unwrap_or(false);
    let secure=if forwarded_https||origin_https{"; Secure"}else{""};
    let mut response_headers=axum::http::HeaderMap::new();
    response_headers.insert(header::SET_COOKIE,HeaderValue::from_str(&format!("twilight_admin={}; Path=/; HttpOnly; SameSite=Lax; Max-Age=43200{}",token,secure))
        .map_err(|_|fail(StatusCode::INTERNAL_SERVER_ERROR,"Could not create admin session"))?);
    Ok((response_headers,Json(json!({"authenticated":true,"expires_in":43200}))))
}

async fn admin_session(State(state):State<AppState>,headers:axum::http::HeaderMap)
    -> Result<Json<Value>,(StatusCode,Json<ApiError>)> {
    if !authorize_admin(&state,&headers).await{return Err(fail(StatusCode::UNAUTHORIZED,"Admin session is not active"));}
    Ok(Json(json!({"authenticated":true})))
}

async fn admin_logout(State(state):State<AppState>,headers:axum::http::HeaderMap)
    -> Result<impl IntoResponse,(StatusCode,Json<ApiError>)> {
    if let Some(token)=cookie_value(&headers,"twilight_admin"){
        let digest=hex::encode(Sha256::digest(token.as_bytes()));
        let _=sqlx::query("DELETE FROM admin_sessions WHERE token_hash=?").bind(digest).execute(&state.db).await;
    }
    let mut response_headers=axum::http::HeaderMap::new();
    response_headers.insert(header::SET_COOKIE,HeaderValue::from_static("twilight_admin=; Path=/; HttpOnly; Secure; SameSite=None; Max-Age=0"));
    Ok((response_headers,Json(json!({"authenticated":false}))))
}


async fn branding(State(state):State<AppState>) -> Result<Json<Value>,(StatusCode,Json<ApiError>)> {
    let logo=sqlx::query_scalar::<_,String>("SELECT value FROM store_settings WHERE key='store_logo'")
        .fetch_optional(&state.db).await.map_err(|e|fail(StatusCode::INTERNAL_SERVER_ERROR,e.to_string()))?.unwrap_or_default();
    Ok(Json(json!({"logo":logo})))
}
async fn admin_branding(State(state):State<AppState>,headers:axum::http::HeaderMap,Json(input):Json<BrandingInput>) -> Result<Json<Value>,(StatusCode,Json<ApiError>)> {
    if !authorize_admin(&state,&headers).await{return Err(fail(StatusCode::UNAUTHORIZED,"Admin login required"));}
    if !input.logo.is_empty() && (!["data:image/png;base64,","data:image/jpeg;base64,","data:image/webp;base64,","data:image/gif;base64,"].iter().any(|p|input.logo.starts_with(p)) || input.logo.len()>3_600_000) {
        return Err(fail(StatusCode::BAD_REQUEST,"Use a PNG, JPG, WebP, or GIF image no larger than 2.5 MB."));
    }
    sqlx::query("INSERT INTO store_settings(key,value) VALUES('store_logo',?) ON CONFLICT(key) DO UPDATE SET value=excluded.value")
        .bind(&input.logo).execute(&state.db).await.map_err(|e|fail(StatusCode::INTERNAL_SERVER_ERROR,e.to_string()))?;
    Ok(Json(json!({"logo":input.logo})))
}
async fn admin_product_image(State(state):State<AppState>,Path(id):Path<String>,headers:axum::http::HeaderMap,Json(input):Json<ImageInput>) -> Result<Json<Value>,(StatusCode,Json<ApiError>)> {
    if !authorize_admin(&state,&headers).await{return Err(fail(StatusCode::UNAUTHORIZED,"Admin login required"));}
    if !["data:image/png;base64,","data:image/jpeg;base64,","data:image/webp;base64,","data:image/gif;base64,"].iter().any(|p|input.image.starts_with(p)) || input.image.len()>3_600_000 {
        return Err(fail(StatusCode::BAD_REQUEST,"Use a PNG, JPG, WebP, or GIF image no larger than 2.5 MB."));
    }
    let result=sqlx::query("UPDATE products SET image=? WHERE id=? AND active=1").bind(&input.image).bind(id)
        .execute(&state.db).await.map_err(|e|fail(StatusCode::INTERNAL_SERVER_ERROR,e.to_string()))?;
    if result.rows_affected()==0{return Err(fail(StatusCode::NOT_FOUND,"Product not found"));}
    Ok(Json(json!({"image":input.image})))
}

async fn admin_create_product(State(state):State<AppState>,headers:axum::http::HeaderMap,Json(input):Json<ProductInput>)
    -> Result<Json<Product>,(StatusCode,Json<ApiError>)> {
    if !authorize_admin(&state,&headers).await{return Err(fail(StatusCode::UNAUTHORIZED,"Admin login required"));}
    let name=input.name.trim();let category=input.category.trim();
    if name.is_empty()||name.len()>100||category.is_empty()||category.len()>40||input.description.len()>1000||
        !input.price.is_finite()||input.price<=0.0||input.price>1_000_000.0 {
        return Err(fail(StatusCode::BAD_REQUEST,"Invalid product fields"));
    }
    if let Some(ref image)=input.image {
        if !["data:image/png;base64,","data:image/jpeg;base64,","data:image/webp;base64,","data:image/gif;base64,"].iter().any(|p|image.starts_with(p)) || image.len()>3_600_000 {
            return Err(fail(StatusCode::BAD_REQUEST,"Use a PNG, JPG, WebP, or GIF image no larger than 2.5 MB."));
        }
    }
    let id=format!("tw-{}",Uuid::new_v4().simple());
    let minor=(input.price*100.0).round() as i64;
    sqlx::query("INSERT INTO products(id,name,description,price_minor,currency,category,image) VALUES(?,?,?,?,'PHP',?,?)")
        .bind(&id).bind(name).bind(input.description.trim()).bind(minor).bind(category).bind(&input.image)
        .execute(&state.db).await.map_err(|e|fail(StatusCode::INTERNAL_SERVER_ERROR,e.to_string()))?;
    Ok(Json(Product{id,name:name.into(),description:input.description.trim().into(),price:minor as f64/100.0,currency:"PHP".into(),category:category.into(),image:input.image}))
}

async fn admin_delete_product(State(state):State<AppState>,Path(id):Path<String>,headers:axum::http::HeaderMap)
    -> Result<Json<Value>,(StatusCode,Json<ApiError>)> {
    if !authorize_admin(&state,&headers).await{return Err(fail(StatusCode::UNAUTHORIZED,"Admin login required"));}
    let result=sqlx::query("UPDATE products SET active=0 WHERE id=? AND active=1").bind(id)
        .execute(&state.db).await.map_err(|e|fail(StatusCode::INTERNAL_SERVER_ERROR,e.to_string()))?;
    if result.rows_affected()==0{return Err(fail(StatusCode::NOT_FOUND,"Product not found"));}
    Ok(Json(json!({"deleted":true})))
}

async fn checkout(State(state): State<AppState>, Json(input): Json<CheckoutRequest>)
    -> Result<Json<CheckoutResponse>, (StatusCode, Json<ApiError>)> {
    if input.items.is_empty() || input.items.len()>30 { return Err(fail(StatusCode::BAD_REQUEST,"Cart is empty or too large")); }
    if !(3..=16).contains(&input.player_name.len()) || !input.player_name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { return Err(fail(StatusCode::BAD_REQUEST,"Enter a valid Minecraft username (3-16 letters, numbers, or underscores)")); }
    if !["gcash","maya","paypal"].contains(&input.payment_method.as_str()) {
        return Err(fail(StatusCode::BAD_REQUEST,"Unsupported payment method"));
    }
    let mut lines=Vec::new(); let mut total:i64=0;
    for item in input.items {
        if item.quantity<1 || item.quantity>50 { return Err(fail(StatusCode::BAD_REQUEST,"Invalid item quantity")); }
        let row=sqlx::query_as::<_,(String,String,i64,String)>(
            "SELECT id,name,price_minor,currency FROM products WHERE id=? AND active=1"
        ).bind(&item.product_id).fetch_optional(&state.db).await
          .map_err(|e|fail(StatusCode::INTERNAL_SERVER_ERROR,e.to_string()))?
          .ok_or_else(||fail(StatusCode::BAD_REQUEST,"A product is unavailable"))?;
        total=total.checked_add(row.2.checked_mul(item.quantity).ok_or_else(||fail(StatusCode::BAD_REQUEST,"Cart total overflow"))?)
          .ok_or_else(||fail(StatusCode::BAD_REQUEST,"Cart total overflow"))?;
        lines.push(json!({"product_id":row.0,"name":row.1,"unit_amount":row.2,"quantity":item.quantity,"currency":row.3}));
    }
    let order_id=Uuid::new_v4().to_string();
    let items_json=serde_json::to_string(&lines).unwrap_or_else(|_|"[]".into());
    sqlx::query("INSERT INTO orders(id,payment_method,total_minor,items_json,player_name) VALUES(?,?,?,?,?)")
        .bind(&order_id).bind(&input.payment_method).bind(total).bind(items_json).bind(input.player_name)
        .execute(&state.db).await.map_err(|e|fail(StatusCode::INTERNAL_SERVER_ERROR,e.to_string()))?;

    let result=match input.payment_method.as_str() {
        "gcash" | "maya" => create_paymongo_checkout(&state,&order_id,total,&lines,&input.payment_method).await,
        "paypal" => create_paypal_order(&state,&order_id,total).await,
        _ => unreachable!(),
    };
    match result {
        Ok((url,reference)) => {
            sqlx::query("UPDATE orders SET provider_reference=?,checkout_url=? WHERE id=?")
                .bind(reference).bind(&url).bind(&order_id).execute(&state.db).await
                .map_err(|e|fail(StatusCode::INTERNAL_SERVER_ERROR,e.to_string()))?;
            Ok(Json(CheckoutResponse{order_id,checkout_url:url,provider:input.payment_method}))
        },
        Err(message) => {
            error!("Checkout provider error: {message}");
            let _=sqlx::query("UPDATE orders SET status='checkout_failed' WHERE id=?").bind(&order_id).execute(&state.db).await;
            Err(fail(StatusCode::BAD_GATEWAY,message))
        }
    }
}

async fn create_paymongo_checkout(state:&AppState,order_id:&str,total:i64,lines:&[Value],method:&str)->Result<(String,String),String>{
    if state.config.paymongo_secret.is_empty(){return Err("PayMongo is not configured".into());}
    let payment_type=if method=="gcash"{"gcash"}else{"paymaya"};
    let line_items:Vec<Value>=lines.iter().map(|l|json!({
        "currency":"PHP","amount":l["unit_amount"],"name":l["name"],
        "quantity":l["quantity"],"description":"Twilight Store order"
    })).collect();
    let body=json!({"data":{"attributes":{
        "cancel_url":format!("{}/?checkout=cancelled",state.config.public_url),
        "success_url":format!("{}/?checkout=return&order={}",state.config.public_url,order_id),
        "description":format!("Twilight Store order {order_id}"),
        "line_items":line_items,"payment_method_types":[payment_type],
        "reference_number":order_id,"send_email_receipt":false
    }}});
    let response=state.http.post("https://api.paymongo.com/v2/checkout_sessions")
        .basic_auth(&state.config.paymongo_secret,Some(""))
        .json(&body).send().await.map_err(|e|e.to_string())?;
    let status=response.status();let data:Value=response.json().await.map_err(|e|e.to_string())?;
    if !status.is_success(){return Err(data.to_string());}
    let url=data["data"]["attributes"]["checkout_url"].as_str().ok_or("PayMongo did not return a checkout URL")?.to_string();
    let reference=data["data"]["id"].as_str().unwrap_or(order_id).to_string();
    let _=total;
    Ok((url,reference))
}

async fn create_paypal_order(state:&AppState,order_id:&str,total:i64)->Result<(String,String),String>{
    if state.config.paypal_client_id.is_empty()||state.config.paypal_client_secret.is_empty(){return Err("PayPal is not configured".into());}
    let base=state.config.paypal_base.trim_end_matches('/');
    let token_response=state.http.post(format!("{base}/v1/oauth2/token"))
        .basic_auth(&state.config.paypal_client_id,Some(&state.config.paypal_client_secret))
        .form(&[("grant_type","client_credentials")]).send().await.map_err(|e|e.to_string())?;
    let token_status=token_response.status();let token_data:Value=token_response.json().await.map_err(|e|e.to_string())?;
    if !token_status.is_success(){return Err(token_data.to_string());}
    let token=token_data["access_token"].as_str().ok_or("PayPal access token missing")?;
    let value=format!("{:.2}",total as f64/100.0);
    let response=state.http.post(format!("{base}/v2/checkout/orders"))
        .bearer_auth(token).json(&json!({"intent":"CAPTURE","purchase_units":[{
            "reference_id":order_id,"custom_id":order_id,"amount":{"currency_code":"PHP","value":value}
        }],"application_context":{"brand_name":"Twilight Store","user_action":"PAY_NOW",
            "return_url":format!("{}/?paypal=return&order={}",state.config.public_url,order_id),
            "cancel_url":format!("{}/?paypal=cancel",state.config.public_url)}}))
        .send().await.map_err(|e|e.to_string())?;
    let status=response.status();let data:Value=response.json().await.map_err(|e|e.to_string())?;
    if !status.is_success(){return Err(data.to_string());}
    let url=data["links"].as_array().and_then(|links|links.iter().find(|l|l["rel"]=="approve"))
        .and_then(|l|l["href"].as_str()).ok_or("PayPal approval URL missing")?.to_string();
    let reference=data["id"].as_str().ok_or("PayPal order ID missing")?.to_string();
    Ok((url,reference))
}

async fn paymongo_webhook(State(state):State<AppState>,headers:axum::http::HeaderMap,body:Bytes)
    -> Result<Json<Value>,(StatusCode,Json<ApiError>)> {
    if state.config.paymongo_webhook_secret.is_empty(){return Err(fail(StatusCode::SERVICE_UNAVAILABLE,"PayMongo webhook secret is not configured"));}
    let header_value=headers.get("paymongo-signature").and_then(|v|v.to_str().ok())
        .ok_or_else(||fail(StatusCode::UNAUTHORIZED,"Missing PayMongo signature"))?;
    let mut parts=HashMap::new();
    for part in header_value.split(','){if let Some((k,v))=part.trim().split_once('='){parts.insert(k.trim(),v.trim());}}
    let timestamp=parts.get("t").ok_or_else(||fail(StatusCode::UNAUTHORIZED,"Invalid signature header"))?;
    let timestamp_num=timestamp.parse::<u64>().map_err(|_|fail(StatusCode::UNAUTHORIZED,"Invalid signature timestamp"))?;
    let now=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    if now.abs_diff(timestamp_num)>300{return Err(fail(StatusCode::UNAUTHORIZED,"Webhook timestamp is outside the accepted window"));}
    let payload:Value=serde_json::from_slice(&body).map_err(|_|fail(StatusCode::BAD_REQUEST,"Invalid webhook JSON"))?;
    let live=payload["data"]["livemode"].as_bool()
        .or_else(||payload["data"]["attributes"]["livemode"].as_bool()).unwrap_or(false);
    let signature=if live{parts.get("li")}else{parts.get("te")}
        .ok_or_else(||fail(StatusCode::UNAUTHORIZED,"Missing mode-specific signature"))?;
    let signed=format!("{}.{}",timestamp,String::from_utf8_lossy(&body));
    let mut mac=Hmac::<Sha256>::new_from_slice(state.config.paymongo_webhook_secret.as_bytes())
        .map_err(|_|fail(StatusCode::INTERNAL_SERVER_ERROR,"Invalid webhook secret"))?;
    mac.update(signed.as_bytes());
    let signature_bytes=hex::decode(*signature).map_err(|_|fail(StatusCode::UNAUTHORIZED,"Malformed webhook signature"))?;
    mac.verify_slice(&signature_bytes).map_err(|_|fail(StatusCode::UNAUTHORIZED,"PayMongo signature verification failed"))?;

    let event_type=payload["data"]["type"].as_str()
        .or(payload["data"]["attributes"]["type"].as_str()).unwrap_or("");
    if event_type!="checkout_session.payment.paid"{return Ok(Json(json!({"received":true,"ignored":true})));}

    // Hosted Checkout v2 places the Checkout Session at data.data.
    let session=payload["data"]["data"].as_object().map(|_|&payload["data"]["data"])
        .or_else(||payload["data"]["attributes"]["data"].as_object().map(|_|&payload["data"]["attributes"]["data"]))
        .ok_or_else(||fail(StatusCode::BAD_REQUEST,"Checkout session resource missing"))?;
    let order_id=session["attributes"]["reference_number"].as_str()
        .ok_or_else(||fail(StatusCode::BAD_REQUEST,"Order reference missing"))?;
    let session_id=session["id"].as_str().unwrap_or("");
    if session_id.is_empty(){return Err(fail(StatusCode::BAD_REQUEST,"Checkout session ID missing"));}
    let payments=session["attributes"]["payments"].as_array()
        .ok_or_else(||fail(StatusCode::BAD_REQUEST,"Payment details missing"))?;
    let paid_payment=payments.iter().find(|p|p["attributes"]["status"]=="paid" || p["status"]=="paid")
        .ok_or_else(||fail(StatusCode::PAYMENT_REQUIRED,"No successful payment is present"))?;
    let payment_attributes=if paid_payment["attributes"].is_object(){&paid_payment["attributes"]}else{paid_payment};
    let paid_amount=payment_attributes["amount"].as_i64()
        .ok_or_else(||fail(StatusCode::BAD_REQUEST,"Paid amount is missing"))?;
    let currency=payment_attributes["currency"].as_str().unwrap_or("");
    if currency!="PHP"{return Err(fail(StatusCode::CONFLICT,"PayMongo currency does not match PHP"));}

    let expected=sqlx::query_as::<_,(i64,String)>("SELECT total_minor,payment_method FROM orders WHERE id=? AND provider_reference=?")
        .bind(order_id).bind(session_id).fetch_optional(&state.db).await
        .map_err(|e|fail(StatusCode::INTERNAL_SERVER_ERROR,e.to_string()))?
        .ok_or_else(||fail(StatusCode::CONFLICT,"Order reference or checkout session did not match"))?;
    if !["gcash","maya"].contains(&expected.1.as_str()){return Err(fail(StatusCode::CONFLICT,"Payment method does not match this order"));}
    if paid_amount!=expected.0{return Err(fail(StatusCode::CONFLICT,"PayMongo amount does not match the order total"));}
    let updated=sqlx::query("UPDATE orders SET status='paid',paid_at=CURRENT_TIMESTAMP WHERE id=? AND provider_reference=? AND status='pending' AND payment_method IN ('gcash','maya')")
        .bind(order_id).bind(session_id).execute(&state.db).await
        .map_err(|e|fail(StatusCode::INTERNAL_SERVER_ERROR,e.to_string()))?;
    let already_paid=sqlx::query_scalar::<_,i64>("SELECT COUNT(*) FROM orders WHERE id=? AND provider_reference=? AND status='paid'")
        .bind(order_id).bind(session_id).fetch_one(&state.db).await.unwrap_or(0)>0;
    if updated.rows_affected()==0 && !already_paid{return Err(fail(StatusCode::CONFLICT,"Order could not be marked paid"));}
    Ok(Json(json!({"received":true,"paid":true,"duplicate":updated.rows_affected()==0})))
}

async fn paypal_capture(State(state):State<AppState>,Json(input):Json<PaypalCaptureRequest>)
    -> Result<Json<Value>,(StatusCode,Json<ApiError>)> {
    let row=sqlx::query_as::<_,(String,String,i64)>("SELECT status,provider_reference,total_minor FROM orders WHERE id=? AND payment_method='paypal'")
        .bind(&input.order_id).fetch_optional(&state.db).await
        .map_err(|e|fail(StatusCode::INTERNAL_SERVER_ERROR,e.to_string()))?
        .ok_or_else(||fail(StatusCode::NOT_FOUND,"PayPal order not found"))?;
    if row.0=="paid"{return Ok(Json(json!({"paid":true,"order_id":input.order_id})));}
    let paypal_id=row.1;
    if paypal_id.is_empty()||state.config.paypal_client_id.is_empty()||state.config.paypal_client_secret.is_empty(){
        return Err(fail(StatusCode::SERVICE_UNAVAILABLE,"PayPal is not configured"));
    }
    let base=state.config.paypal_base.trim_end_matches('/');
    let token_response=state.http.post(format!("{base}/v1/oauth2/token"))
        .basic_auth(&state.config.paypal_client_id,Some(&state.config.paypal_client_secret))
        .form(&[("grant_type","client_credentials")]).send().await
        .map_err(|e|fail(StatusCode::BAD_GATEWAY,e.to_string()))?;
    let token_status=token_response.status();let token_data:Value=token_response.json().await
        .map_err(|e|fail(StatusCode::BAD_GATEWAY,e.to_string()))?;
    if !token_status.is_success(){return Err(fail(StatusCode::BAD_GATEWAY,"PayPal authentication failed"));}
    let token=token_data["access_token"].as_str().ok_or_else(||fail(StatusCode::BAD_GATEWAY,"PayPal access token missing"))?;
    let response=state.http.post(format!("{base}/v2/checkout/orders/{paypal_id}/capture"))
        .bearer_auth(token).json(&json!({})).send().await
        .map_err(|e|fail(StatusCode::BAD_GATEWAY,e.to_string()))?;
    let status=response.status();let data:Value=response.json().await.map_err(|e|fail(StatusCode::BAD_GATEWAY,e.to_string()))?;
    if !status.is_success() && data["status"]!="COMPLETED"{return Err(fail(StatusCode::BAD_GATEWAY,"PayPal capture was not completed"));}
    if data["status"]!="COMPLETED"{return Err(fail(StatusCode::PAYMENT_REQUIRED,"PayPal has not completed this payment"));}
    let capture=&data["purchase_units"][0]["payments"]["captures"][0];
    let amount=capture["amount"]["value"].as_str().unwrap_or("");
    let currency=capture["amount"]["currency_code"].as_str().unwrap_or("");
    let expected=format!("{:.2}",row.2 as f64/100.0);
    if currency!="PHP"||amount!=expected{return Err(fail(StatusCode::CONFLICT,"Captured amount does not match the order total"));}
    sqlx::query("UPDATE orders SET status='paid',paid_at=CURRENT_TIMESTAMP WHERE id=? AND status='pending'")
        .bind(&input.order_id).execute(&state.db).await
        .map_err(|e|fail(StatusCode::INTERNAL_SERVER_ERROR,e.to_string()))?;
    Ok(Json(json!({"paid":true,"order_id":input.order_id})))
}

#[derive(Deserialize)]
struct PaypalWebhookEnvelope<'a> {
    #[serde(borrow)]
    webhook_event: &'a RawValue,
}

async fn paypal_webhook(State(state):State<AppState>,headers:axum::http::HeaderMap,body:Bytes)
    -> Result<Json<Value>,(StatusCode,Json<ApiError>)> {
    if state.config.paypal_webhook_id.is_empty(){return Err(fail(StatusCode::SERVICE_UNAVAILABLE,"PayPal webhook ID is not configured"));}
    let header_value=|name:&'static str| -> Result<String,(StatusCode,Json<ApiError>)> {
        headers.get(name).and_then(|v|v.to_str().ok()).map(str::to_owned)
            .ok_or_else(||fail(StatusCode::UNAUTHORIZED,format!("Missing PayPal header: {name}")))
    };
    let transmission_id=header_value("paypal-transmission-id")?;
    let transmission_time=header_value("paypal-transmission-time")?;
    let cert_url=header_value("paypal-cert-url")?;
    let auth_algo=header_value("paypal-auth-algo")?;
    let transmission_sig=header_value("paypal-transmission-sig")?;
    if !cert_url.starts_with("https://api.paypal.com/") && !cert_url.starts_with("https://api.sandbox.paypal.com/") {
        return Err(fail(StatusCode::UNAUTHORIZED,"Untrusted PayPal certificate URL"));
    }
    let envelope:PaypalWebhookEnvelope<'_>=serde_json::from_slice(&body)
        .map_err(|_|fail(StatusCode::BAD_REQUEST,"Invalid PayPal webhook JSON"))?;
    let event:Value=serde_json::from_str(envelope.webhook_event.get())
        .map_err(|_|fail(StatusCode::BAD_REQUEST,"Invalid PayPal webhook event"))?;

    let base=state.config.paypal_base.trim_end_matches('/');
    let token_response=state.http.post(format!("{base}/v1/oauth2/token"))
        .basic_auth(&state.config.paypal_client_id,Some(&state.config.paypal_client_secret))
        .form(&[("grant_type","client_credentials")]).send().await
        .map_err(|e|fail(StatusCode::BAD_GATEWAY,e.to_string()))?;
    let token_status=token_response.status();
    let token_data:Value=token_response.json().await.map_err(|e|fail(StatusCode::BAD_GATEWAY,e.to_string()))?;
    if !token_status.is_success(){return Err(fail(StatusCode::BAD_GATEWAY,"PayPal authentication failed"));}
    let token=token_data["access_token"].as_str()
        .ok_or_else(||fail(StatusCode::BAD_GATEWAY,"PayPal access token missing"))?;

    // Preserve the exact raw webhook_event JSON for PayPal's postback verifier.
    let verify_body=format!(
        "{{\"transmission_id\":{},\"transmission_time\":{},\"cert_url\":{},\"auth_algo\":{},\"transmission_sig\":{},\"webhook_id\":{},\"webhook_event\":{}}}",
        serde_json::to_string(&transmission_id).unwrap(),
        serde_json::to_string(&transmission_time).unwrap(),
        serde_json::to_string(&cert_url).unwrap(),
        serde_json::to_string(&auth_algo).unwrap(),
        serde_json::to_string(&transmission_sig).unwrap(),
        serde_json::to_string(&state.config.paypal_webhook_id).unwrap(),
        envelope.webhook_event.get()
    );
    let verify_response=state.http.post(format!("{base}/v1/notifications/verify-webhook-signature"))
        .bearer_auth(token).header(header::CONTENT_TYPE,"application/json").body(verify_body).send().await
        .map_err(|e|fail(StatusCode::BAD_GATEWAY,e.to_string()))?;
    let verify_status=verify_response.status();
    let verification:Value=verify_response.json().await.map_err(|e|fail(StatusCode::BAD_GATEWAY,e.to_string()))?;
    if !verify_status.is_success() || verification["verification_status"]!="SUCCESS" {
        return Err(fail(StatusCode::UNAUTHORIZED,"PayPal webhook signature verification failed"));
    }

    if event["event_type"]!="PAYMENT.CAPTURE.COMPLETED" {
        return Ok(Json(json!({"received":true,"ignored":true})));
    }
    let resource=&event["resource"];
    if resource["status"]!="COMPLETED"{return Err(fail(StatusCode::PAYMENT_REQUIRED,"PayPal capture is not completed"));}
    let paypal_order_id=resource["supplementary_data"]["related_ids"]["order_id"].as_str()
        .ok_or_else(||fail(StatusCode::BAD_REQUEST,"PayPal order reference missing"))?;
    let amount=resource["amount"]["value"].as_str().unwrap_or("");
    let currency=resource["amount"]["currency_code"].as_str().unwrap_or("");
    let row=sqlx::query_as::<_,(String,i64)>("SELECT id,total_minor FROM orders WHERE provider_reference=? AND payment_method='paypal'")
        .bind(paypal_order_id).fetch_optional(&state.db).await
        .map_err(|e|fail(StatusCode::INTERNAL_SERVER_ERROR,e.to_string()))?
        .ok_or_else(||fail(StatusCode::NOT_FOUND,"PayPal order does not match a store order"))?;
    let expected=format!("{:.2}",row.1 as f64/100.0);
    if currency!="PHP" || amount!=expected{return Err(fail(StatusCode::CONFLICT,"PayPal capture amount or currency does not match the order"));}
    let updated=sqlx::query("UPDATE orders SET status='paid',paid_at=CURRENT_TIMESTAMP WHERE id=? AND provider_reference=? AND status='pending' AND payment_method='paypal'")
        .bind(&row.0).bind(paypal_order_id).execute(&state.db).await
        .map_err(|e|fail(StatusCode::INTERNAL_SERVER_ERROR,e.to_string()))?;
    let already_paid=sqlx::query_scalar::<_,i64>("SELECT COUNT(*) FROM orders WHERE id=? AND status='paid'")
        .bind(&row.0).fetch_one(&state.db).await.unwrap_or(0)>0;
    if updated.rows_affected()==0 && !already_paid{return Err(fail(StatusCode::CONFLICT,"PayPal order could not be marked paid"));}
    Ok(Json(json!({"received":true,"paid":true,"duplicate":updated.rows_affected()==0})))
}

async fn plugin_ack(State(state):State<AppState>,Path(order_id):Path<String>,headers:axum::http::HeaderMap)
    -> Result<Json<Value>,(StatusCode,Json<ApiError>)> {
    let supplied=headers.get(header::AUTHORIZATION).and_then(|v|v.to_str().ok()).unwrap_or("");
    let expected=format!("Bearer {}",state.config.plugin_token);
    if state.config.plugin_token.is_empty()||supplied!=expected{return Err(fail(StatusCode::UNAUTHORIZED,"Invalid plugin token"));}
    let result=sqlx::query("UPDATE orders SET delivered_at=CURRENT_TIMESTAMP WHERE id=? AND status='paid' AND delivered_at IS NULL")
        .bind(order_id).execute(&state.db).await.map_err(|e|fail(StatusCode::INTERNAL_SERVER_ERROR,e.to_string()))?;
    Ok(Json(json!({"acknowledged":result.rows_affected()>0})))
}

async fn plugin_claims(State(state):State<AppState>,headers:axum::http::HeaderMap)->Result<Json<Vec<Value>>,(StatusCode,Json<ApiError>)>{
    let supplied=headers.get(header::AUTHORIZATION).and_then(|v|v.to_str().ok()).unwrap_or("");
    let expected=format!("Bearer {}",state.config.plugin_token);
    if state.config.plugin_token.is_empty()||supplied!=expected{return Err(fail(StatusCode::UNAUTHORIZED,"Invalid plugin token"));}
    let rows=sqlx::query_as::<_,(String,String,String)>(
        "SELECT id,items_json,COALESCE(player_name,'') FROM orders WHERE status='paid' AND delivered_at IS NULL ORDER BY created_at LIMIT 100"
    ).fetch_all(&state.db).await.map_err(|e|fail(StatusCode::INTERNAL_SERVER_ERROR,e.to_string()))?;
    Ok(Json(rows.into_iter().map(|(id,items,player)|json!({"order_id":id,"items":serde_json::from_str::<Value>(&items).unwrap_or(json!([])),"player_name":player})).collect()))
}

#[tokio::main]
async fn main()->Result<(),Box<dyn std::error::Error>>{
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt().with_env_filter("info").init();
    let database_url=env::var("DATABASE_URL").unwrap_or_else(|_|"sqlite://twilight-store.db".into());
    let options=database_url.parse::<sqlx::sqlite::SqliteConnectOptions>()?.create_if_missing(true);
    let db=SqlitePoolOptions::new().max_connections(5).connect_with(options).await?;
    sqlx::migrate!("./migrations").run(&db).await?;
    for (id,name,description,price,category) in [
        ("tw-001","Twilight Premium","A premium membership with exclusive server perks.",24900_i64,"Ranks"),
        ("tw-002","Celestial Rank","Stand out with additional privileges and cosmetics.",49900_i64,"Ranks"),
        ("tw-003","2,500 Credits","A balance top-up for the in-game store.",9900_i64,"Currency"),
        ("tw-004","Mystery Crate","A curated collection of rare in-game rewards.",14900_i64,"Items"),
    ] {
        sqlx::query("INSERT OR IGNORE INTO products(id,name,description,price_minor,currency,category) VALUES(?,?,?,?, 'PHP', ?)")
            .bind(id).bind(name).bind(description).bind(price).bind(category).execute(&db).await?;
    }
    let config=Config{
        paymongo_secret:env::var("PAYMONGO_SECRET_KEY").unwrap_or_default(),
        paymongo_webhook_secret:env::var("PAYMONGO_WEBHOOK_SECRET").unwrap_or_default(),
        paypal_client_id:env::var("PAYPAL_CLIENT_ID").unwrap_or_default(),
        paypal_client_secret:env::var("PAYPAL_CLIENT_SECRET").unwrap_or_default(),
        paypal_base:env::var("PAYPAL_BASE_URL").unwrap_or_else(|_|"https://api-m.sandbox.paypal.com".into()),
        paypal_webhook_id:env::var("PAYPAL_WEBHOOK_ID").unwrap_or_default(),
        public_url:env::var("PUBLIC_STORE_URL").unwrap_or_else(|_|"http://localhost:5173".into()),
        plugin_token:env::var("PLUGIN_API_TOKEN").unwrap_or_default(),
        admin_token:env::var("ADMIN_API_TOKEN").unwrap_or_default(),
        initial_user:env::var("INTIAL_USER").or_else(|_|env::var("INITIAL_USER")).unwrap_or_else(|_|"Twilight".into()),
        initial_pass:env::var("INITIAL_PASS").unwrap_or_else(|_|"Twilight".into()),
        initial_gmail:env::var("INITIAL_GMAIL").unwrap_or_else(|_|"twilight@twilightsmp.com".into()),
    };
    let origin=env::var("WEB_ORIGIN").ok().filter(|value|!value.trim().is_empty()).or_else(||env::var("PUBLIC_STORE_URL").ok()).unwrap_or_else(||"http://localhost:5173".into());
    let cors=CorsLayer::new().allow_origin(origin.parse::<HeaderValue>()?).allow_methods([Method::GET,Method::POST,Method::OPTIONS]).allow_headers([header::CONTENT_TYPE,header::AUTHORIZATION,header::COOKIE]).allow_credentials(true);
    let state=AppState{db,http:Client::new(),config:Arc::new(config)};
    let app=Router::new().route("/health",get(health)).route("/api/admin/login",post(admin_login)).route("/api/admin/session",get(admin_session)).route("/api/admin/logout",post(admin_logout)).route("/api/products",get(products)).route("/api/branding",get(branding)).route("/api/admin/branding",post(admin_branding)).route("/api/admin/products/:id/image",axum::routing::put(admin_product_image)).route("/api/admin/products",post(admin_create_product)).route("/api/admin/products/:id",axum::routing::delete(admin_delete_product))
        .route("/api/checkout",post(checkout)).route("/api/checkout/paypal/capture",post(paypal_capture)).route("/api/webhooks/paymongo",post(paymongo_webhook))
        .route("/api/webhooks/paypal",post(paypal_webhook)).route("/api/plugin/claims",get(plugin_claims)).route("/api/plugin/claims/:order_id/ack",post(plugin_ack))
        .with_state(state).layer(DefaultBodyLimit::max(4 * 1024 * 1024)).layer(cors).layer(TraceLayer::new_for_http());
    let addr=SocketAddr::from(([0,0,0,0],env::var("PORT").ok().and_then(|v|v.parse().ok()).unwrap_or(8080)));
    info!("Twilight Store API listening on {addr}");
    let listener=tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener,app).await?;
    Ok(())
}
