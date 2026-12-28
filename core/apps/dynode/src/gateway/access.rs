use std::time::Instant;

use gem_tracing::{DurationMs, info_with_fields, log_with_fields};
use http::StatusCode;
use reqwest::Method;

use super::route::Route;
use crate::proxy::transport::TransportError;
use crate::proxy::{generate_request_id, response_log};

pub(super) struct AccessLog<'a> {
    id: String,
    source: &'a str,
    group: &'a str,
    service: &'a str,
    method: &'a Method,
    uri: &'a str,
    user_agent: &'a str,
    start: Instant,
}

impl<'a> AccessLog<'a> {
    pub(super) fn new(source: &'a str, group: &'a str, route: &'a Route, method: &'a Method, uri: &'a str, user_agent: &'a str) -> Self {
        Self {
            id: generate_request_id(),
            source,
            group,
            service: &route.service,
            method,
            uri,
            user_agent,
            start: Instant::now(),
        }
    }

    pub(super) fn rejected(method: &'a Method, uri: &'a str, user_agent: &'a str, status: u16, reason: &str) {
        let access = Self {
            id: generate_request_id(),
            source: "none",
            group: "none",
            service: "none",
            method,
            uri,
            user_agent,
            start: Instant::now(),
        };
        access.request();
        access.unavailable(status, reason);
    }

    pub(super) fn request(&self) {
        info_with_fields!(
            "Incoming request",
            id = self.id,
            source = self.source,
            group = self.group,
            service = self.service,
            method = self.method.as_str(),
            uri = self.uri,
            user_agent = self.user_agent,
        );
    }

    pub(super) fn failover(&self, endpoint: &str, host: &str, status: u16) {
        info_with_fields!(
            "Upstream error",
            id = self.id,
            source = self.source,
            group = self.group,
            service = self.service,
            endpoint = endpoint,
            remote_host = host,
            method = self.method.as_str(),
            uri = self.uri,
            status = status,
            duration = DurationMs(self.start.elapsed()),
        );
    }

    pub(super) fn upstream_failed(&self, endpoint: &str, host: &str, error: &TransportError) {
        info_with_fields!(
            "Upstream error",
            id = self.id,
            source = self.source,
            group = self.group,
            service = self.service,
            endpoint = endpoint,
            remote_host = host,
            method = self.method.as_str(),
            uri = self.uri,
            status = StatusCode::BAD_GATEWAY.as_u16(),
            error = error,
            duration = DurationMs(self.start.elapsed()),
        );
    }

    pub(super) fn unavailable(&self, status: u16, reason: &str) {
        log_with_fields!(
            response_log(status),
            "Proxy response",
            id = self.id,
            source = self.source,
            group = self.group,
            service = self.service,
            endpoint = "none",
            remote_host = "none",
            method = self.method.as_str(),
            uri = self.uri,
            status = status,
            error = reason,
            duration = DurationMs(self.start.elapsed()),
        );
    }

    pub(super) fn response(&self, endpoint: &str, host: &str, status: u16) {
        log_with_fields!(
            response_log(status),
            "Proxy response",
            id = self.id,
            source = self.source,
            group = self.group,
            service = self.service,
            endpoint = endpoint,
            remote_host = host,
            method = self.method.as_str(),
            uri = self.uri,
            status = status,
            duration = DurationMs(self.start.elapsed()),
        );
    }
}
