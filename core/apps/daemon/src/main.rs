mod consumers;
mod device_signer;
mod health;
mod metrics;
mod model;
mod parser;
mod reporters;
mod shutdown;
mod worker;

use std::str::FromStr;
use std::sync::{Arc, Mutex};

use crate::metrics::checker::CheckerMetrics;
use crate::metrics::indexer::IndexerMetrics;
use crate::model::{ConsumerOptions, ConsumerService, DaemonService, WorkerOptions, WorkerService};
use crate::reporters::checker::CheckerReporter;
use crate::reporters::consumer::ConsumerReporter;
use crate::reporters::job::JobReporter;
use crate::shutdown::ShutdownReceiver;
use crate::worker::context::WorkerContext;
use crate::worker::runtime::WorkerRuntime;
use checker::{Checker, HttpCheckClient, load_config};
use gem_tracing::{error_with_fields, info_with_fields};
use job_runner::JobHandle;
use services::Services;
use services::fiat::FiatMetrics;
use services::notifications::PushMetrics;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;
use streamer::{Backoff, ConsumerStatusReporter};

#[tokio::main]
pub async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let service_arg = args.iter().skip(1).map(String::as_str).collect::<Vec<_>>().join(" ");

    let service = DaemonService::from_str(&service_arg).unwrap_or_else(|error| {
        panic!("{error}\nUsage examples:\n daemon parser\n daemon parser ethereum\n daemon worker alerter\n daemon worker prices jupiter\n daemon consumer indexer transactions fetch_transactions\n daemon device_signer\n daemon checker");
    });

    let settings = settings::Settings::new().unwrap().with_postgres_application_name(&service.name().replace(' ', "_")).unwrap();

    info_with_fields!("daemon start", service = service.name());

    match service {
        DaemonService::Setup => {
            services::setup::run_setup(settings).await.expect("Setup failed");
        }
        DaemonService::SetupDev => {
            services::setup::run_setup_dev(settings).await.expect("Setup dev failed");
        }
        DaemonService::Worker(opts) => {
            let services = match opts.service {
                Some(worker) => vec![worker],
                None => WorkerService::all(),
            };
            run_worker_services(settings, &services, opts).await.expect("Worker failed");
        }
        DaemonService::Parser(chain) => {
            let parser_metrics = Arc::new(metrics::parser::ParserMetrics::new());
            let (shutdown_sender, shutdown) = shutdown::channel();
            let (health_state, server) = health::spawn_server(parser_metrics.clone(), bind_address(&settings), serve_config(&settings, settings.parser.shutdown.timeout), shutdown.clone());
            parser::run(settings, chain, health_state, parser_metrics, shutdown_sender, shutdown).await.expect("Parser failed");
            server.await.ok();
        }
        DaemonService::Consumer(opts) => {
            let services = match opts.service {
                Some(consumer) => vec![consumer],
                None => ConsumerService::all(),
            };
            run_consumer_services(settings, &services, opts).await.expect("Consumer failed");
        }
        DaemonService::DeviceSigner => run_device_signer(settings).await.expect("Device signer failed"),
        DaemonService::Checker => run_checker(settings).await.expect("Checker failed"),
    }
}

async fn run_device_signer(settings: settings::Settings) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let signer = device_signer::router(&settings.daemon.signer.key.secret)?;
    let health_state = Arc::new(health::HealthState::new());
    let router = health::router(health_state.clone(), Arc::new(metrics::Metrics::new(vec![]))).merge(signer);
    let (shutdown_sender, shutdown) = shutdown::channel();
    shutdown::spawn_signal_handler(shutdown_sender);
    health_state.set_ready();
    http_server::serve(router, bind_address(&settings), serve_config(&settings, settings.daemon.shutdown.timeout), shutdown).await
}

async fn run_checker(settings: settings::Settings) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let config = load_config()?;
    let metrics = Arc::new(CheckerMetrics::new());
    let (shutdown_sender, shutdown) = shutdown::channel();
    let (health_state, server) = health::spawn_server(metrics.clone(), bind_address(&settings), serve_config(&settings, settings.daemon.shutdown.timeout), shutdown.clone());
    shutdown::spawn_signal_handler(shutdown_sender);
    health_state.set_ready();
    info_with_fields!("checker start", checks = config.checks.len());
    let reporter = Arc::new(CheckerReporter::new(metrics));
    Checker::run(config, &settings.daemon.signer.key.secret, Arc::new(HttpCheckClient::new()?), reporter, shutdown).await?;
    server.await?;
    Ok(())
}

fn serve_config(settings: &settings::Settings, grace: std::time::Duration) -> http_server::ServeConfig {
    http_server::ServeConfig {
        header_read_timeout: settings.server.header.timeout,
        grace,
    }
}

fn bind_address(settings: &settings::Settings) -> std::net::SocketAddr {
    settings.daemon.bind.parse().unwrap_or_else(|error| panic!("invalid daemon.bind {}: {error}", settings.daemon.bind))
}

async fn run_worker_services(settings: settings::Settings, workers: &[WorkerService], options: WorkerOptions) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    if workers.is_empty() {
        info_with_fields!("no worker services requested", status = "ok");
        return Ok(());
    }

    let settings = Arc::new(settings);
    let (shutdown_sender, shutdown) = shutdown::channel();
    let shutdown_timeout = settings.daemon.shutdown.timeout;

    let services = Services::new(settings.clone())?;
    let mut schedules = Vec::new();
    for worker in workers {
        schedules.push((*worker, services.job_schedule(worker.as_ref()).await?));
    }

    let service_name = workers.first().map(AsRef::as_ref).unwrap_or("worker");
    let job_metrics = Arc::new(metrics::job::JobMetrics::new(service_name));
    let transaction_metrics = Arc::new(metrics::transactions::TransactionMetrics::default());
    let price_alert_metrics = Arc::new(metrics::alerter::AlerterMetrics::default());
    let perpetual_metrics = Arc::new(metrics::perpetuals::PerpetualPositionMetrics::default());
    let composite = Arc::new(metrics::Metrics::new(vec![job_metrics.clone(), transaction_metrics.clone(), price_alert_metrics.clone(), perpetual_metrics.clone()]));
    let (health_state, server) = health::spawn_server(composite, bind_address(&settings), serve_config(&settings, shutdown_timeout), shutdown.clone());

    let signal_handle = shutdown::spawn_signal_handler(shutdown_sender);

    let worker_jobs: Vec<_> = futures::future::join_all(schedules.into_iter().map(|(svc, schedule)| {
        let reporter = Arc::new(JobReporter::new(job_metrics.clone()));
        let runtime = WorkerRuntime::new(reporter, schedule);
        let context = WorkerContext::new(services.clone(), runtime, options.job.clone(), transaction_metrics.clone(), price_alert_metrics.clone(), perpetual_metrics.clone());
        let shutdown = shutdown.clone();
        async move {
            match svc.run_jobs(context, shutdown).await {
                Ok(handles) => Some((svc, handles)),
                Err(error) => {
                    error_with_fields!("worker init failed", &*error, worker = svc.as_ref());
                    None
                }
            }
        }
    }))
    .await
    .into_iter()
    .flatten()
    .collect();

    let job_count: usize = worker_jobs.iter().map(|(_, jobs)| jobs.len()).sum();
    health_state.set_ready();
    info_with_fields!("workers ready", workers = worker_jobs.len(), jobs = job_count);

    signal_handle.await.ok();

    if worker_jobs.is_empty() {
        info_with_fields!("no workers started", status = "ok");
        return Ok(());
    }

    let status_tracks = collect_status_tracks(&worker_jobs);
    log_pending_workers(&status_tracks, "waiting for worker shutdown");

    let handles_only: Vec<_> = worker_jobs.into_iter().flat_map(|(_, jobs)| jobs.into_iter().map(JobHandle::into_handle)).collect();
    let completed = shutdown::wait_with_timeout(handles_only, shutdown_timeout).await;
    server.await.ok();

    if !completed {
        log_pending_workers(&status_tracks, "force-stopping unfinished jobs");
    }

    info_with_fields!("all workers stopped", status = "ok");
    Ok(())
}

struct WorkerStatusTrack {
    worker: WorkerService,
    jobs: Vec<(String, Arc<AtomicBool>)>,
}

fn collect_status_tracks(handles: &[(WorkerService, Vec<JobHandle>)]) -> Vec<WorkerStatusTrack> {
    handles
        .iter()
        .map(|(worker, jobs)| WorkerStatusTrack {
            worker: *worker,
            jobs: jobs.iter().map(|job| (job.name().to_string(), job.status_flag())).collect(),
        })
        .collect()
}

fn log_pending_workers(tracks: &[WorkerStatusTrack], message: &str) {
    for track in tracks {
        let pending: Vec<_> = track.jobs.iter().filter_map(|(name, flag)| if flag.load(Ordering::Relaxed) { None } else { Some(name.clone()) }).collect();
        if pending.is_empty() {
            continue;
        }
        info_with_fields!(message, worker = track.worker.as_ref(), jobs = pending.join(", "));
    }
}

async fn run_consumer_services(settings: settings::Settings, services: &[ConsumerService], options: ConsumerOptions) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    if services.is_empty() {
        info_with_fields!("no consumer services requested", status = "ok");
        return Ok(());
    }

    let settings = Arc::new(settings);
    let (shutdown_sender, shutdown) = shutdown::channel();
    let signal_handle = shutdown::spawn_signal_handler(shutdown_sender);

    let consumer_metrics = Arc::new(metrics::consumer::ConsumerMetrics::new());
    let notification_metrics = Arc::new(metrics::notifications::NotificationMetrics::default());
    let indexer_metrics = Arc::new(IndexerMetrics::default());
    let fiat_metrics = Arc::new(metrics::fiat::FiatTransactionMetrics::default());
    let composite = Arc::new(metrics::Metrics::new(vec![consumer_metrics.clone(), notification_metrics.clone(), indexer_metrics.clone(), fiat_metrics.clone()]));
    let service_metrics = ConsumerServiceMetrics {
        notifications: notification_metrics,
        indexer: indexer_metrics,
        fiat: fiat_metrics,
    };
    let (health_state, server) = health::spawn_server(composite, bind_address(&settings), serve_config(&settings, settings.consumer.shutdown.timeout), shutdown.clone());
    let reporter: Arc<dyn ConsumerStatusReporter> = Arc::new(ConsumerReporter::new(consumer_metrics));
    let failures = Arc::new(Mutex::new(Vec::new()));

    health_state.set_ready();

    let handles: Vec<_> = services
        .iter()
        .map(|service| {
            let svc = *service;
            let svc_name = svc.name();
            let settings = settings.clone();
            let reporter = reporter.clone();
            let service_metrics = service_metrics.clone();
            let shutdown = shutdown.clone();
            let failures = failures.clone();
            let options = options.clone();
            let health_state = health_state.clone();
            tokio::spawn(async move {
                let mut backoff = Backoff::new(consumers::stream_retry(&settings.consumer.restart));
                loop {
                    if *shutdown.borrow() {
                        break;
                    }
                    let started = Instant::now();
                    match run_consumer((*settings.as_ref()).clone(), svc, shutdown.clone(), reporter.clone(), service_metrics.clone(), options.clone()).await {
                        Ok(_) => {
                            info_with_fields!("consumer stopped", consumer = svc_name, status = "ok");
                            break;
                        }
                        Err(error) => {
                            let message = error.to_string();
                            error_with_fields!("consumer failed", &*error, consumer = svc_name);
                            if let Ok(mut list) = failures.lock() {
                                list.push(format!("{}: {}", svc_name, message));
                            }
                            let delay = backoff.failed(started.elapsed());
                            health_state.mark_down();
                            if shutdown::sleep_or_shutdown(delay, &shutdown).await {
                                break;
                            }
                            health_state.mark_up();
                            info_with_fields!("consumer restarting", consumer = svc_name, attempt = backoff.failures());
                        }
                    }
                }
            })
        })
        .collect();

    signal_handle.await.ok();
    futures::future::join_all(handles).await;
    server.await.ok();

    match failures.lock() {
        Ok(errors) if errors.is_empty() => {
            info_with_fields!("all consumers stopped", status = "ok");
            Ok(())
        }
        Ok(errors) => Err(errors.join(", ").into()),
        Err(_) => Err("failed to inspect consumer results".into()),
    }
}

#[derive(Clone)]
struct ConsumerServiceMetrics {
    notifications: Arc<dyn PushMetrics>,
    indexer: Arc<IndexerMetrics>,
    fiat: Arc<dyn FiatMetrics>,
}

async fn run_consumer(
    settings: settings::Settings,
    service: ConsumerService,
    shutdown: ShutdownReceiver,
    reporter: Arc<dyn ConsumerStatusReporter>,
    metrics: ConsumerServiceMetrics,
    options: ConsumerOptions,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    match service {
        ConsumerService::Store => consumers::run_consumer_store(settings, shutdown, reporter, metrics.indexer).await,
        ConsumerService::Indexer(indexer) => consumers::run_consumer_indexer(settings, indexer, shutdown, reporter, metrics.indexer, options.indexer).await,
        ConsumerService::Notifications => consumers::notifications::run(settings, shutdown, reporter, metrics.notifications).await,
        ConsumerService::Rewards => consumers::run_consumer_rewards(settings, shutdown, reporter).await,
        ConsumerService::Support => consumers::run_consumer_support(settings, shutdown, reporter).await,
        ConsumerService::Fiat => consumers::run_consumer_fiat(settings, shutdown, reporter, metrics.fiat).await,
    }
}
