macro_rules! permission {
    ($guard:ident, $access:expr) => {
        impl<S> FromRequestParts<S> for $guard
        where
            S: Send + Sync,
            Arc<AccessClient>: FromRef<S>,
        {
            type Rejection = ApiError;

            async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
                authorize(parts, state, $access).await.map(|_| $guard)
            }
        }
    };
}

pub mod api_client;
pub mod device;
pub mod webhook;
