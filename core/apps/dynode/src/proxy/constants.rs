use reqwest::header;

pub const JSON_CONTENT_TYPE: &str = "application/json";
pub const JSON_HEADER: header::HeaderValue = header::HeaderValue::from_static(JSON_CONTENT_TYPE);
pub const GRPC_STATUS: header::HeaderName = header::HeaderName::from_static("grpc-status");
