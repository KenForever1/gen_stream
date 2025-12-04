use warp::{Filter, Reply, Rejection};
use std::time::{Duration};

// // Request logging middleware
// pub fn with_request_logging() -> impl Filter<Extract = (), Error = std::convert::Infallible> + Copy {
//     warp::any().map(|| ()).with(warp::log::custom(|info| {
//         debug!(
//             "{} {} {} {}ms {}",
//             info.method(),
//             info.path(),
//             info.status(),
//             info.elapsed().as_millis(),
//             info.remote_addr().map(|addr| addr.to_string()).unwrap_or_else(|| "unknown".to_string())
//         );
//     }))
// }

// // Rate limiting middleware (simple implementation)
// pub fn with_rate_limit() -> impl Filter<Extract = (), Error = Rejection> + Clone {
//     // This is a simplified rate limiting implementation
//     // In production, you'd want to use a more sophisticated solution
//     warp::any().map(|| ()).boxed()
// }

// // Request timeout middleware
// pub fn with_timeout(timeout: Duration) -> impl Filter<Extract = (), Error = Rejection> + Clone {
//     let timeout = timeout.clone();
//     warp::any().and_then(move || async move {
//         tokio::time::sleep(timeout).await;
//         Ok::<(), Rejection>(())
//     })
// }

// // Authentication middleware (placeholder for future implementation)
// pub fn with_auth() -> impl Filter<Extract = (), Error = Rejection> + Clone {
//     warp::any().map(|| ()).boxed()
// }

// Request validation middleware
pub fn with_json_validation<T: serde::de::DeserializeOwned + Send>() -> impl Filter<Extract = (T,), Error = Rejection> + Clone {
    warp::body::json::<T>()
}

// CORS middleware
pub fn cors() -> warp::cors::Builder {
    warp::cors()
        .allow_any_origin()
        .allow_headers(vec![
            "authorization",
            "content-type",
            "accept",
            "origin",
            "user-agent",
            "x-requested-with",
        ])
        .allow_methods(vec![
            "GET",
            "POST",
            "PUT",
            "DELETE",
            "OPTIONS",
            "PATCH",
        ])
        .max_age(Duration::from_secs(86400))
}

// Security headers middleware
// pub fn with_security_headers() -> impl Filter<Extract = (impl Reply,), Error = std::convert::Infallible> + Copy {
//     warp::any().map(|| {
//         warp::reply::with_headers(
//             warp::reply(),
//             [
//                 ("X-Content-Type-Options", "nosniff"),
//                 ("X-Frame-Options", "DENY"),
//                 ("X-XSS-Protection", "1; mode=block"),
//                 ("Referrer-Policy", "strict-origin-when-cross-origin"),
//             ]
//                 .iter()
//                 .cloned()
//                 .collect(),
//         )
//     })
// }

// Compression middleware
pub fn with_compression() -> impl Filter<Extract = (impl Reply,), Error = std::convert::Infallible> + Clone {
    warp::any().map(|| warp::reply())
}

// Request ID middleware
pub fn with_request_id() -> impl Filter<Extract = (String,), Error = std::convert::Infallible> + Clone {
    warp::any().map(|| uuid::Uuid::new_v4().to_string())
}

// Metrics middleware
// pub fn with_metrics() -> impl Filter<Extract = (), Error = std::convert::Infallible> + Clone {
//     warp::any().map(|| ()).boxed()
// }

// API versioning middleware
pub fn with_api_version() -> impl Filter<Extract = (String,), Error = Rejection> + Clone {
    warp::header::<String>("api-version")
        .or(warp::path::param::<String>())
        .unify()
        .and_then(|version: String| async move {
            // Validate API version
            match version.as_str() {
                "v1" | "1.0" => Ok(version),
                _ => Err(warp::reject::custom(crate::error::AppError::BadRequest(
                    format!("Unsupported API version: {}", version)
                ))),
            }
        })
}

// Content negotiation middleware
pub fn with_content_negotiation() -> impl Filter<Extract = (String,), Error = Rejection> + Clone {
    warp::header::<String>("accept")
        .or(warp::any().map(|| "application/json".to_string()))
        .unify()
        .and_then(|accept: String| async move {
            // Parse Accept header and determine response format
            if accept.contains("application/json") {
                Ok::<String, Rejection>("application/json".to_string())
            } else if accept.contains("text/html") {
                Ok::<String, Rejection>("text/html".to_string())
            } else {
                // Default to JSON
                Ok::<String, Rejection>("application/json".to_string())
            }
        })
}

// Cache control middleware
pub fn with_cache_control(max_age: u64) -> impl Filter<Extract = (impl Reply,), Error = std::convert::Infallible> + Copy {
    warp::any().map(move || {
        warp::reply::with_header(
            warp::reply(),
            "Cache-Control",
            &format!("public, max-age={}", max_age),
        )
    })
}

// Request size limit middleware
pub fn with_size_limit(limit: u64) -> impl Filter<Extract = (), Error = Rejection> + Copy {
    warp::body::content_length_limit(limit)
}

// Custom middleware composition
// pub fn compose_middleware() -> impl Filter<Extract = (), Error = Rejection> + Clone {
//     with_request_logging()
//         .and(with_rate_limit())
//         .and(with_metrics())
//         .map(|| ())
// }

#[cfg(test)]
mod tests {
    use super::*;
    // use warp::test;
    // #[tokio::test]
    // async fn test_cors_headers() {
    //     let cors = cors().build();

    //     let response = test::request()
    //         .method("OPTIONS")
    //         .path("/api/test")
    //         .header("origin", "http://localhost:3000")
    //         .reply(&cors);

    //     assert_eq!(response.status(), 200);
    //     // Check for CORS headers
    //     assert!(response.headers().get("access-control-allow-origin").is_some());
    // }

    // #[tokio::test]
    // async fn test_request_id_generation() {
    //     let filter = with_request_id();

    //     let request_id = test::request()
    //         .method("GET")
    //         .path("/test")
    //         .filter(&filter)
    //         .await
    //         .unwrap();

    //     assert!(!request_id.is_empty());
    //     assert!(uuid::Uuid::parse_str(&request_id).is_ok());
    // }

    // #[tokio::test]
    // async fn test_api_version_validation() {
    //     let filter = with_api_version();

    //     // Valid version
    //     let result = test::request()
    //         .method("GET")
    //         .path("/v1/test")
    //         .filter(&filter)
    //         .await;

    //     assert!(result.is_ok());

    //     // Invalid version
    //     let result = test::request()
    //         .method("GET")
    //         .path("/v2/test")
    //         .filter(&filter)
    //         .await;

    //     assert!(result.is_err());
    // }
}
