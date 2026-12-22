use std::{
    hint::black_box,
    net::SocketAddr,
    path::PathBuf,
    process::ExitCode,
    sync::Arc,
    time::{Duration, Instant},
};

use bytes::Bytes;
use clap::Parser;
use pumpkin_config::{AdvancedConfiguration, BasicConfiguration, TelemetryConfig};
use pumpkin_core::{
    data::VanillaData,
    entity::r#type::from_type,
    net::{
        PacketRateLimiter,
        java::{JavaReadHalf, JavaWriteHalf, pending::PendingConnection},
    },
    serve_java_connection,
    server::Server,
    world::entity_islands::{TickReach, partition},
};
use pumpkin_data::{dimension::Dimension, entity::EntityType, packet::CURRENT_MC_VERSION};
use pumpkin_protocol::{
    ClientPacket, ConnectionState, RawPacket, ServerPacket,
    codec::var_int::VarInt,
    java::{
        client::{
            config::{CFinishConfig, CKnownPacks},
            login::CLoginSuccess,
            play::{CLogin, CPlayerPosition},
        },
        packet_decoder::TCPNetworkDecoder,
        packet_encoder::TCPNetworkEncoder,
        server::{
            config::{SAcknowledgeFinishConfig, SClientInformationConfig, SKnownPacks},
            handshake::SHandShake,
            login::{SLoginAcknowledged, SLoginStart},
            play::{SConfirmTeleport, SPlayerLoaded, SPlayerPosition},
        },
    },
    packet::MultiVersionJavaPacket,
    ser::NetworkWriteExt,
};
use pumpkin_util::{
    PermissionLvl,
    math::{boundingbox::BoundingBox, vector2::Vector2, vector3::Vector3},
    world_seed::Seed,
};
use pumpkin_world::chunk::ChunkData;
use serde::Serialize;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use tokio::{
    io::{AsyncWrite, BufReader, BufWriter},
    net::{TcpListener, TcpStream},
    task::JoinSet,
    time::timeout,
};
use tokio_util::{sync::CancellationToken, task::TaskTracker};
use uuid::Uuid;

const BENCH_SEED: Seed = Seed(42);
const PACKET_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Parser, Debug)]
#[command(name = "oxidium-bench", about = "Reproducible Oxidium benchmark harness")]
struct Cli {
    /// Scenario to run: all, tick-floor, entity-islands, chunk-pipeline, bot-load
    #[arg(long, default_value = "all")]
    scenario: String,

    /// Label for this benchmark run (e.g. upstream-baseline, stage02-anticheat, stage03-opt)
    #[arg(long, default_value = "run")]
    label: String,

    /// Optional JSON output file path
    #[arg(long)]
    output: Option<PathBuf>,

    /// Number of bots for bot-load scenario
    #[arg(long, default_value_t = 12)]
    bots: usize,

    /// Measured ticks for tick-based scenarios
    #[arg(long, default_value_t = 200)]
    ticks: usize,
}

#[derive(Debug, Clone, Serialize)]
struct LatencyStats {
    samples: usize,
    mean_ms: f64,
    p50_ms: f64,
    p95_ms: f64,
    p99_ms: f64,
    max_ms: f64,
    over_50ms_count: usize,
    over_50ms_pct: f64,
    effective_tps: f64,
}

#[derive(Debug, Clone, Serialize)]
struct MicroStats {
    samples: usize,
    mean_us: f64,
    p50_us: f64,
    p95_us: f64,
    p99_us: f64,
    max_us: f64,
}

#[derive(Debug, Clone, Serialize)]
struct TickFloorResult {
    idle_world_tick_us: MicroStats,
    update_tick_times_us: MicroStats,
    rss_mb: f64,
}

#[derive(Debug, Clone, Serialize)]
struct EntityIslandsResult {
    partition_256e_64p_us: MicroStats,
    world_tick_64: LatencyStats,
    world_tick_256: LatencyStats,
    world_tick_512: LatencyStats,
    rss_mb: f64,
}

#[derive(Debug, Clone, Serialize)]
struct ChunkPipelineResult {
    total_chunks: usize,
    initial_batch_chunks: usize,
    shift_batch_chunks: usize,
    total_ms: f64,
    chunks_per_sec: f64,
    initial_chunks_per_sec: f64,
    shift_chunks_per_sec: f64,
    chunk_latency: LatencyStats,
    rss_mb: f64,
}

#[derive(Debug, Clone, Serialize)]
struct BotLoadResult {
    bot_count: usize,
    measured_ticks: usize,
    login_ms: f64,
    packets_sent: usize,
    mspt: LatencyStats,
    rss_before_mb: f64,
    rss_after_mb: f64,
    rss_delta_per_bot_mb: f64,
}

#[derive(Debug, Clone, Serialize)]
struct AntiCheatBenchResult {
    iterations: usize,
    movement_ns_per_op: f64,
    combat_ns_per_op: f64,
    block_ns_per_op: f64,
    packet_burst_ns_per_op: f64,
    vanilla_trace_false_positives: u64,
    exploit_samples_rejected: u64,
}

#[derive(Debug, Clone, Serialize)]
struct BenchReport {
    label: String,
    git_commit: String,
    build_profile: String,
    logical_cpus: usize,
    total_memory_gib: f64,
    tick_floor: Option<TickFloorResult>,
    entity_islands: Option<EntityIslandsResult>,
    chunk_pipeline: Option<ChunkPipelineResult>,
    bot_load: Option<BotLoadResult>,
    anticheat: Option<AntiCheatBenchResult>,
}

fn current_rss_mb(sys: &mut System, pid: Pid) -> f64 {
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing().with_memory(),
    );
    sys.process(pid)
        .map_or(0.0, |p| p.memory() as f64 / (1024.0 * 1024.0))
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn compute_latency_stats(durations_ns: &[u64]) -> LatencyStats {
    let mut ms: Vec<f64> = durations_ns
        .iter()
        .map(|&ns| ns as f64 / 1_000_000.0)
        .collect();
    ms.sort_by(f64::total_cmp);
    let sum: f64 = ms.iter().sum();
    let mean_ms = if ms.is_empty() {
        0.0
    } else {
        sum / ms.len() as f64
    };
    let over_50 = ms.iter().filter(|&&v| v > 50.0).count();
    let effective_tps = if mean_ms <= 50.0 {
        20.0
    } else {
        (1000.0 / mean_ms).min(20.0)
    };
    LatencyStats {
        samples: ms.len(),
        mean_ms,
        p50_ms: percentile(&ms, 0.50),
        p95_ms: percentile(&ms, 0.95),
        p99_ms: percentile(&ms, 0.99),
        max_ms: ms.last().copied().unwrap_or(0.0),
        over_50ms_count: over_50,
        over_50ms_pct: if ms.is_empty() {
            0.0
        } else {
            (over_50 as f64 / ms.len() as f64) * 100.0
        },
        effective_tps,
    }
}

fn compute_micro_stats(durations_ns: &[u64]) -> MicroStats {
    let mut us: Vec<f64> = durations_ns.iter().map(|&ns| ns as f64 / 1_000.0).collect();
    us.sort_by(f64::total_cmp);
    let sum: f64 = us.iter().sum();
    MicroStats {
        samples: us.len(),
        mean_us: if us.is_empty() {
            0.0
        } else {
            sum / us.len() as f64
        },
        p50_us: percentile(&us, 0.50),
        p95_us: percentile(&us, 0.95),
        p99_us: percentile(&us, 0.99),
        max_us: us.last().copied().unwrap_or(0.0),
    }
}

fn bench_configs(temp_dir: &tempfile::TempDir) -> (BasicConfiguration, AdvancedConfiguration) {
    let basic_config = BasicConfiguration {
        default_level_name: temp_dir.path().to_string_lossy().into_owned(),
        seed: BENCH_SEED,
        allow_nether: false,
        allow_end: false,
        allow_chat_reports: false,
        op_permission_level: PermissionLvl::Four,
        ..Default::default()
    };

    let mut advanced_config = AdvancedConfiguration::default();
    advanced_config.networking.java.online_mode = false;
    advanced_config.networking.java.encryption = false;
    advanced_config.networking.java.compression.enabled = false;
    advanced_config.networking.java.keep_alive_time = 600;
    advanced_config.networking.bedrock.enabled = false;
    advanced_config.networking.bedrock.online_mode = false;
    advanced_config.networking.bedrock.authentication.enabled = false;
    advanced_config.player_data.save_player_data = false;
    advanced_config.advancement.save_advancements = false;
    advanced_config.update_checker.enabled = false;

    (basic_config, advanced_config)
}

async fn create_bench_server(temp_dir: &tempfile::TempDir) -> Result<Arc<Server>, String> {
    let (basic_config, advanced_config) = bench_configs(temp_dir);
    Server::new(
        basic_config,
        advanced_config,
        TelemetryConfig::default(),
        VanillaData::default(),
        Vec::new(),
    )
    .await
    .map_err(|err| format!("Failed to initialize bench Server: {err}"))
}

async fn bench_tick_floor(sys: &mut System, pid: Pid) -> Result<TickFloorResult, String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let server = create_bench_server(&dir).await?;

    // Warmup
    for _ in 0..50 {
        server.tick();
        server.update_tick_times(100_000);
    }

    let mut tick_ns = Vec::with_capacity(1000);
    for _ in 0..1000 {
        let t0 = Instant::now();
        server.tick();
        tick_ns.push(t0.elapsed().as_nanos() as u64);
    }

    let mut stats_ns = Vec::with_capacity(2000);
    for _ in 0..2000 {
        let t0 = Instant::now();
        server.update_tick_times(1_500_000);
        stats_ns.push(t0.elapsed().as_nanos() as u64);
    }

    let rss_mb = current_rss_mb(sys, pid);
    server.stop();
    server.shutdown().await;

    Ok(TickFloorResult {
        idle_world_tick_us: compute_micro_stats(&tick_ns),
        update_tick_times_us: compute_micro_stats(&stats_ns),
        rss_mb,
    })
}

fn bench_partition_micro() -> MicroStats {
    let nodes: Vec<(i32, TickReach)> = (0..256i32)
        .map(|i| {
            let x = f64::from((i % 16) * 24);
            let z = f64::from((i / 16) * 24);
            let body = BoundingBox::new(
                Vector3::new(x, 64.0, z),
                Vector3::new(x + 0.8, 65.8, z + 0.8),
            );
            let area = body.expand(6.0, 4.0, 6.0);
            (
                i,
                TickReach {
                    body,
                    entities: area,
                    players: area.expand(4.0, 4.0, 4.0),
                    block_reads: area,
                    block_writes: None,
                    global: false,
                    links: Vec::new(),
                },
            )
        })
        .collect();
    let idle: Vec<(i32, BoundingBox)> = (0..64i32)
        .map(|i| {
            let x = f64::from((i % 8) * 48) + 12.0;
            let z = f64::from((i / 8) * 48) + 12.0;
            (
                1000 + i,
                BoundingBox::new(
                    Vector3::new(x, 64.0, z),
                    Vector3::new(x + 0.8, 65.8, z + 0.8),
                ),
            )
        })
        .collect();
    let players: Vec<(i32, BoundingBox)> = (0..64i32)
        .map(|i| {
            let x = f64::from((i % 8) * 48) + 3.0;
            let z = f64::from((i / 8) * 48) + 3.0;
            (
                2000 + i,
                BoundingBox::new(
                    Vector3::new(x, 64.0, z),
                    Vector3::new(x + 1.6, 66.8, z + 1.6),
                ),
            )
        })
        .collect();

    for _ in 0..50 {
        black_box(partition(&nodes, &idle, &players));
    }

    let mut samples = Vec::with_capacity(500);
    for _ in 0..500 {
        let t0 = Instant::now();
        black_box(partition(&nodes, &idle, &players));
        samples.push(t0.elapsed().as_nanos() as u64);
    }
    compute_micro_stats(&samples)
}

async fn bench_world_entities(count: usize, measured_ticks: usize) -> Result<LatencyStats, String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let server = create_bench_server(&dir).await?;
    let world = server.get_world_from_dimension(&Dimension::OVERWORLD);

    for i in 0..count {
        let cx = (i as i32 % 16) * 4;
        let cz = (i as i32 / 16) * 4;
        let chunk = Vector2::new(cx, cz);
        world
            .level
            .loaded_chunks
            .entry(chunk)
            .or_insert_with(|| ChunkData::empty_sync(chunk.x, chunk.y));
        world
            .forced_chunks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(chunk);
        let pos = Vector3::new(f64::from(cx * 16) + 8.5, 64.0, f64::from(cz * 16) + 8.5);
        world.add_entity_silent(from_type(
            &EntityType::ARMOR_STAND,
            pos,
            &world,
            Uuid::new_v4(),
        ));
    }

    for _ in 0..20 {
        server.tick();
    }

    let mut samples = Vec::with_capacity(measured_ticks);
    for _ in 0..measured_ticks {
        let t0 = Instant::now();
        server.tick();
        samples.push(t0.elapsed().as_nanos() as u64);
    }

    server.stop();
    server.shutdown().await;
    Ok(compute_latency_stats(&samples))
}

async fn bench_entity_islands(
    measured_ticks: usize,
    sys: &mut System,
    pid: Pid,
) -> Result<EntityIslandsResult, String> {
    let partition_256e_64p_us = bench_partition_micro();
    let world_tick_64 = bench_world_entities(64, measured_ticks).await?;
    let world_tick_256 = bench_world_entities(256, measured_ticks).await?;
    let world_tick_512 = bench_world_entities(512, measured_ticks).await?;
    let rss_mb = current_rss_mb(sys, pid);
    Ok(EntityIslandsResult {
        partition_256e_64p_us,
        world_tick_64,
        world_tick_256,
        world_tick_512,
        rss_mb,
    })
}

async fn bench_chunk_pipeline(sys: &mut System, pid: Pid) -> Result<ChunkPipelineResult, String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let server = create_bench_server(&dir).await?;
    let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
    let level = &world.level;

    let mut latencies_ns = Vec::with_capacity(120);

    // Phase 1: 7x7 initial chunk square (-3..=3, -3..=3) = 49 chunks concurrently
    let t_total = Instant::now();
    let t_init = Instant::now();
    let mut set = JoinSet::new();
    for cx in -3..=3i32 {
        for cz in -3..=3i32 {
            let lvl = level.clone();
            set.spawn(async move {
                let t0 = Instant::now();
                lvl.get_or_fetch_chunk(Vector2::new(cx, cz), |_| ()).await;
                t0.elapsed().as_nanos() as u64
            });
        }
    }
    let mut initial_count = 0usize;
    while let Some(res) = set.join_next().await {
        let ns = res.map_err(|e| format!("chunk task failed: {e}"))?;
        latencies_ns.push(ns);
        initial_count += 1;
    }
    let init_secs = t_init.elapsed().as_secs_f64();

    // Phase 2: Sliding shift (+4 chunks along X: 4..=7, -3..=3) = 28 new chunks
    let t_shift = Instant::now();
    let mut set2 = JoinSet::new();
    for cx in 4..=7i32 {
        for cz in -3..=3i32 {
            let lvl = level.clone();
            set2.spawn(async move {
                let t0 = Instant::now();
                lvl.get_or_fetch_chunk(Vector2::new(cx, cz), |_| ()).await;
                t0.elapsed().as_nanos() as u64
            });
        }
    }
    let mut shift_count = 0usize;
    while let Some(res) = set2.join_next().await {
        let ns = res.map_err(|e| format!("chunk shift task failed: {e}"))?;
        latencies_ns.push(ns);
        shift_count += 1;
    }
    let shift_secs = t_shift.elapsed().as_secs_f64();
    let total_secs = t_total.elapsed().as_secs_f64();
    let total_chunks = initial_count + shift_count;
    let rss_mb = current_rss_mb(sys, pid);

    server.stop();
    server.shutdown().await;

    Ok(ChunkPipelineResult {
        total_chunks,
        initial_batch_chunks: initial_count,
        shift_batch_chunks: shift_count,
        total_ms: total_secs * 1000.0,
        chunks_per_sec: total_chunks as f64 / total_secs.max(1e-6),
        initial_chunks_per_sec: initial_count as f64 / init_secs.max(1e-6),
        shift_chunks_per_sec: shift_count as f64 / shift_secs.max(1e-6),
        chunk_latency: compute_latency_stats(&latencies_ns),
        rss_mb,
    })
}

struct BenchBot {
    reader: TCPNetworkDecoder<BufReader<JavaReadHalf>>,
    writer: TCPNetworkEncoder<BufWriter<JavaWriteHalf>>,
    position: Vector3<f64>,
}

async fn send_framed_packet<P: ClientPacket + MultiVersionJavaPacket, W: AsyncWrite + Unpin>(
    writer: &mut TCPNetworkEncoder<BufWriter<W>>,
    packet: &P,
) -> Result<(), String> {
    let packet_id = P::to_id(CURRENT_MC_VERSION);
    let mut buf = Vec::new();
    buf.write_var_int(&VarInt(packet_id))
        .map_err(|err| format!("Failed to write packet id {packet_id}: {err:?}"))?;
    packet
        .write_packet_data(&mut buf, &CURRENT_MC_VERSION)
        .map_err(|err| format!("Failed to serialize packet {packet_id}: {err:?}"))?;
    writer
        .write_packet(Bytes::from(buf))
        .await
        .map_err(|err| format!("Failed to write packet to socket: {err}"))?;
    writer
        .flush()
        .await
        .map_err(|err| format!("Failed to flush socket: {err}"))
}

impl BenchBot {
    async fn send_packet<P: ClientPacket + MultiVersionJavaPacket>(
        &mut self,
        packet: &P,
    ) -> Result<(), String> {
        send_framed_packet(&mut self.writer, packet).await
    }

    async fn next_packet(&mut self) -> Result<RawPacket, String> {
        match timeout(PACKET_TIMEOUT, self.reader.get_raw_packet()).await {
            Ok(Ok(pkt)) => Ok(pkt),
            Ok(Err(err)) => Err(format!("Bot packet decode error: {err}")),
            Err(_) => Err("Bot timed out waiting for packet".to_string()),
        }
    }

    async fn connect_and_join(addr: SocketAddr, name: &str) -> Result<Self, String> {
        let stream = TcpStream::connect(addr)
            .await
            .map_err(|err| format!("Bot '{name}' connect failed: {err}"))?;
        let _ = stream.set_nodelay(true);
        let (read_half, write_half) = stream.into_split();

        let mut bot = Self {
            reader: TCPNetworkDecoder::new(BufReader::new(Box::new(read_half))),
            writer: TCPNetworkEncoder::new(BufWriter::new(Box::new(write_half))),
            position: Vector3::new(0.0, 0.0, 0.0),
        };

        bot.send_packet(&SHandShake {
            protocol_version: VarInt(CURRENT_MC_VERSION.protocol_version()),
            server_address: "127.0.0.1".into(),
            server_port: addr.port(),
            next_state: ConnectionState::Login,
        })
        .await?;

        bot.send_packet(&SLoginStart {
            name: name.into(),
            uuid: Uuid::new_v4(),
        })
        .await?;

        let login_success_id = CLoginSuccess::to_id(CURRENT_MC_VERSION);
        loop {
            let pkt = bot.next_packet().await?;
            if pkt.id == login_success_id {
                break;
            }
        }
        bot.send_packet(&SLoginAcknowledged).await?;

        bot.send_packet(&SClientInformationConfig {
            locale: "en_us",
            view_distance: 4,
            chat_mode: VarInt(0),
            chat_colors: true,
            skin_parts: 0x7F,
            main_hand: VarInt(1),
            text_filtering: false,
            server_listing: true,
        })
        .await?;

        let known_packs_id = CKnownPacks::to_id(CURRENT_MC_VERSION);
        let finish_config_id = CFinishConfig::to_id(CURRENT_MC_VERSION);
        loop {
            let pkt = bot.next_packet().await?;
            if pkt.id == known_packs_id {
                bot.send_packet(&SKnownPacks {
                    known_packs: Vec::new(),
                })
                .await?;
            } else if pkt.id == finish_config_id {
                bot.send_packet(&SAcknowledgeFinishConfig).await?;
                break;
            }
        }

        let play_login_id = CLogin::to_id(CURRENT_MC_VERSION);
        let player_pos_id = CPlayerPosition::to_id(CURRENT_MC_VERSION);
        let mut saw_play_login = false;
        let mut saw_initial_pos = false;
        while !(saw_play_login && saw_initial_pos) {
            let pkt = bot.next_packet().await?;
            if pkt.id == play_login_id {
                saw_play_login = true;
            } else if pkt.id == player_pos_id {
                let mut slice = &pkt.payload[..];
                let pos_pkt = CPlayerPosition::read(&mut slice, &CURRENT_MC_VERSION)
                    .map_err(|err| format!("Failed to read CPlayerPosition: {err}"))?;
                bot.position = pos_pkt.position;
                bot.send_packet(&SConfirmTeleport {
                    teleport_id: pos_pkt.teleport_id,
                    position: pos_pkt.position,
                    yaw: pos_pkt.yaw,
                    pitch: pos_pkt.pitch,
                })
                .await?;
                bot.send_packet(&SPlayerLoaded).await?;
                saw_initial_pos = true;
            }
        }
        Ok(bot)
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "end-to-end bot load orchestrator sets up listener, bots, warmup, measurement, and clean shutdown"
)]
async fn bench_bot_load(
    bot_count: usize,
    measured_ticks: usize,
    sys: &mut System,
    pid: Pid,
) -> Result<BotLoadResult, String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let server = create_bench_server(&dir).await?;
    let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
    let info = world.level_info.load();
    let spawn_chunk = Vector2::new(info.spawn_x >> 4, info.spawn_z >> 4);
    world.level.get_or_fetch_chunk(spawn_chunk, |_| ()).await;

    let rss_before_mb = current_rss_mb(sys, pid);

    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| format!("Failed to bind TCP listener: {e}"))?;
    let local_addr = listener
        .local_addr()
        .map_err(|e| format!("Failed to get local addr: {e}"))?;

    let cancel = CancellationToken::new();
    let tasks = TaskTracker::new();
    let loop_tasks = tasks.clone();
    let accept_server = server.clone();
    let accept_cancel = cancel.clone();
    tasks.spawn(async move {
        let mut next_id = 1u64;
        loop {
            tokio::select! {
                () = accept_cancel.cancelled() => break,
                accepted = listener.accept() => {
                    let Ok((conn, addr)) = accepted else { continue; };
                    let _ = conn.set_nodelay(true);
                    let id = next_id;
                    next_id += 1;
                    let srv = accept_server.clone();
                    loop_tasks.spawn(async move {
                        let limiter = PacketRateLimiter::from_config(
                            &srv.advanced_config.networking.java.packet_limiter,
                        );
                        let pending = PendingConnection::new(
                            conn,
                            addr,
                            id,
                            limiter,
                            Arc::downgrade(&srv),
                        );
                        serve_java_connection(srv, pending).await;
                    });
                }
            }
        }
    });

    let t_login = Instant::now();
    let mut join_set = JoinSet::new();
    for i in 0..bot_count {
        let name = format!("BenchBot{i:02}");
        join_set.spawn(async move { BenchBot::connect_and_join(local_addr, &name).await });
    }
    let mut bots = Vec::with_capacity(bot_count);
    while let Some(res) = join_set.join_next().await {
        let bot = res.map_err(|e| format!("bot join task panicked: {e}"))??;
        bots.push(bot);
    }

    // Drain sockets in background so TCP write buffers never backpressure the server
    let mut bot_writers = Vec::with_capacity(bot_count);
    let mut bot_positions = Vec::with_capacity(bot_count);
    let drain_cancel = cancel.clone();
    for bot in bots {
        let mut reader = bot.reader;
        let stop = drain_cancel.clone();
        tasks.spawn(async move {
            loop {
                tokio::select! {
                    () = stop.cancelled() => break,
                    res = reader.get_raw_packet() => {
                        if res.is_err() {
                            break;
                        }
                    }
                }
            }
        });
        bot_writers.push(bot.writer);
        bot_positions.push(bot.position);
    }

    for _ in 0..200 {
        server.tick();
        if server.get_player_count() >= bot_count {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let login_ms = t_login.elapsed().as_secs_f64() * 1000.0;

    // Warmup 20 ticks
    for _ in 0..20 {
        server.tick();
    }

    let mut tick_ns = Vec::with_capacity(measured_ticks);
    let mut packets_sent = 0usize;
    for tick_idx in 0..measured_ticks {
        let angle = (tick_idx as f64) * 0.15;
        for i in 0..bot_count {
            let phase = angle + (i as f64) * 0.5;
            let dx = 0.21 * phase.cos();
            let dz = 0.21 * phase.sin();
            bot_positions[i].x += dx;
            bot_positions[i].z += dz;
            let pkt = SPlayerPosition {
                position: bot_positions[i],
                collision: 1,
            };
            if send_framed_packet(&mut bot_writers[i], &pkt).await.is_ok() {
                packets_sent += 1;
            }
        }
        tokio::task::yield_now().await;
        let t0 = Instant::now();
        server.tick();
        let elapsed = t0.elapsed().as_nanos() as u64;
        server.update_tick_times(elapsed as i64);
        tick_ns.push(elapsed);
    }

    let rss_after_mb = current_rss_mb(sys, pid);
    cancel.cancel();
    drop(bot_writers);
    for player in server.get_all_players() {
        player.remove().await;
        server.remove_player(&player);
    }
    tasks.close();
    tasks.wait().await;
    server.stop();
    server.shutdown().await;

    Ok(BotLoadResult {
        bot_count,
        measured_ticks,
        login_ms,
        packets_sent,
        mspt: compute_latency_stats(&tick_ns),
        rss_before_mb,
        rss_after_mb,
        rss_delta_per_bot_mb: if bot_count == 0 {
            0.0
        } else {
            (rss_after_mb - rss_before_mb).max(0.0) / bot_count as f64
        },
    })
}

#[expect(
    clippy::too_many_lines,
    reason = "runs all four AntiCheat hot-path microbenchmarks and exploit rejection verification"
)]
fn bench_anticheat() -> AntiCheatBenchResult {
    use oxidium_anticheat::{
        AntiCheatConfig, BlockInteractContext, CheckVerdict, CombatContext, MovementContext,
        PlayerAntiCheatState,
    };

    let config = AntiCheatConfig::default();
    let mut state = PlayerAntiCheatState::new();
    for _ in 0..25 {
        state.on_tick(&config);
    }

    let iters: usize = 200_000;

    // 1. Movement check hot path (realistic vanilla walk trace)
    let t_move = Instant::now();
    let mut x = 0.0f64;
    for i in 0..iters {
        if i % 20 == 0 {
            state.on_tick(&config);
        }
        let next_x = x + 0.215;
        let ctx = MovementContext {
            from: [x, 64.0, 0.0],
            to: [next_x, 64.0, 0.0],
            yaw: Some(90.0),
            pitch: Some(0.0),
            on_ground: true,
            was_on_ground: true,
            allow_flying: false,
            is_flying: false,
            is_gliding: false,
            is_spectator: false,
            is_creative: false,
            in_liquid: false,
            on_climbable: false,
            has_levitation: false,
            is_auto_spin_attack: false,
            speed_multiplier: 1.0,
        };
        black_box(state.check_movement(&config, &ctx));
        x = next_x;
    }
    let move_ns = t_move.elapsed().as_nanos() as f64 / iters as f64;
    let vanilla_trace_false_positives = state.telemetry().total_rejects;

    // 2. Combat check hot path
    let mut combat_state = PlayerAntiCheatState::new();
    let combat_ctx = CombatContext {
        eye_pos: [0.0, 65.62, 0.0],
        target_min: [2.5, 64.0, -0.3],
        target_max: [3.1, 65.8, 0.3],
        base_entity_reach: 3.0,
        is_creative: false,
    };
    let t_combat = Instant::now();
    for i in 0..iters {
        if i % 20 == 0 {
            for _ in 0..20 {
                combat_state.on_tick(&config);
            }
        }
        black_box(combat_state.check_combat(&config, &combat_ctx));
    }
    let combat_ns = t_combat.elapsed().as_nanos() as f64 / iters as f64;

    // 3. Block interaction check hot path
    let mut block_state = PlayerAntiCheatState::new();
    let block_ctx = BlockInteractContext {
        eye_pos: [0.5, 65.62, 0.5],
        block_pos: [3, 65, 0],
        base_block_reach: 4.5,
        is_creative: false,
    };
    let t_block = Instant::now();
    for i in 0..iters {
        if i % 20 == 0 {
            for _ in 0..20 {
                block_state.on_tick(&config);
            }
        }
        black_box(block_state.check_block_interaction(&config, &block_ctx));
    }
    let block_ns = t_block.elapsed().as_nanos() as f64 / iters as f64;

    // 4. Packet burst check hot path
    let mut burst_state = PlayerAntiCheatState::new();
    let t_burst = Instant::now();
    for i in 0..iters {
        if i % 32 == 0 {
            burst_state.on_tick(&config);
        }
        black_box(burst_state.check_packet_burst(&config));
    }
    let burst_ns = t_burst.elapsed().as_nanos() as f64 / iters as f64;

    // 5. Verify deterministic exploit rejection samples
    let mut exploit_state = PlayerAntiCheatState::new();
    for _ in 0..25 {
        exploit_state.on_tick(&config);
    }
    let mut exploit_rejected = 0u64;
    let tp_ctx = MovementContext {
        from: [0.0, 64.0, 0.0],
        to: [40.0, 64.0, 0.0],
        yaw: Some(0.0),
        pitch: Some(0.0),
        on_ground: true,
        was_on_ground: true,
        allow_flying: false,
        is_flying: false,
        is_gliding: false,
        is_spectator: false,
        is_creative: false,
        in_liquid: false,
        on_climbable: false,
        has_levitation: false,
        is_auto_spin_attack: false,
        speed_multiplier: 1.0,
    };
    if matches!(
        exploit_state.check_movement(&config, &tp_ctx),
        CheckVerdict::Reject(_)
    ) {
        exploit_rejected += 1;
    }
    let far_combat = CombatContext {
        target_min: [9.0, 64.0, -0.3],
        target_max: [9.6, 65.8, 0.3],
        ..combat_ctx
    };
    if matches!(
        exploit_state.check_combat(&config, &far_combat),
        CheckVerdict::Reject(_)
    ) {
        exploit_rejected += 1;
    }
    let far_block = BlockInteractContext {
        block_pos: [15, 65, 0],
        ..block_ctx
    };
    if matches!(
        exploit_state.check_block_interaction(&config, &far_block),
        CheckVerdict::Reject(_)
    ) {
        exploit_rejected += 1;
    }

    AntiCheatBenchResult {
        iterations: iters,
        movement_ns_per_op: move_ns,
        combat_ns_per_op: combat_ns,
        block_ns_per_op: block_ns,
        packet_burst_ns_per_op: burst_ns,
        vanilla_trace_false_positives,
        exploit_samples_rejected: exploit_rejected,
    }
}

fn current_git_commit() -> String {
    std::process::Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map_or_else(|| "unknown".to_string(), |s| s.trim().to_string())
}

#[expect(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::too_many_lines,
    reason = "CLI benchmark harness orchestrates scenarios and outputs metrics to stdout/stderr"
)]
#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let _ = rayon::ThreadPoolBuilder::new()
        .thread_name(|i| format!("Rayon-Bench-{i}"))
        .build_global();

    let mut sys = match System::new_all() {
        Ok(sys) => sys,
        Err(err) => {
            eprintln!("Failed to initialize sysinfo::System: {err}");
            return ExitCode::FAILURE;
        }
    };
    let pid = Pid::from_u32(std::process::id());
    let logical_cpus = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let total_memory_gib = sys.total_memory() as f64 / (1024.0 * 1024.0 * 1024.0);
    let build_profile = if cfg!(debug_assertions) {
        "debug".to_string()
    } else {
        "optimized".to_string()
    };

    let run_all = cli.scenario == "all";
    let mut report = BenchReport {
        label: cli.label.clone(),
        git_commit: current_git_commit(),
        build_profile,
        logical_cpus,
        total_memory_gib,
        tick_floor: None,
        entity_islands: None,
        chunk_pipeline: None,
        bot_load: None,
        anticheat: None,
    };

    println!(
        "=== Oxidium Bench [{}] commit={} profile={} cpus={} ===",
        report.label, report.git_commit, report.build_profile, report.logical_cpus
    );

    if run_all || cli.scenario == "tick-floor" {
        match bench_tick_floor(&mut sys, pid).await {
            Ok(res) => {
                println!(
                    "[tick-floor] idle_tick p50={:.2}us p95={:.2}us p99={:.2}us | update_tick_times p50={:.2}us p95={:.2}us | rss={:.1}MB",
                    res.idle_world_tick_us.p50_us,
                    res.idle_world_tick_us.p95_us,
                    res.idle_world_tick_us.p99_us,
                    res.update_tick_times_us.p50_us,
                    res.update_tick_times_us.p95_us,
                    res.rss_mb
                );
                report.tick_floor = Some(res);
            }
            Err(err) => {
                eprintln!("[tick-floor] FAILED: {err}");
                return ExitCode::FAILURE;
            }
        }
    }

    if run_all || cli.scenario == "entity-islands" {
        match bench_entity_islands(cli.ticks, &mut sys, pid).await {
            Ok(res) => {
                println!(
                    "[entity-islands] partition(256e/64p) p50={:.1}us p95={:.1}us p99={:.1}us | tick64 p50={:.3}ms p99={:.3}ms | tick256 p50={:.3}ms p99={:.3}ms | tick512 p50={:.3}ms p99={:.3}ms | rss={:.1}MB",
                    res.partition_256e_64p_us.p50_us,
                    res.partition_256e_64p_us.p95_us,
                    res.partition_256e_64p_us.p99_us,
                    res.world_tick_64.p50_ms,
                    res.world_tick_64.p99_ms,
                    res.world_tick_256.p50_ms,
                    res.world_tick_256.p99_ms,
                    res.world_tick_512.p50_ms,
                    res.world_tick_512.p99_ms,
                    res.rss_mb
                );
                report.entity_islands = Some(res);
            }
            Err(err) => {
                eprintln!("[entity-islands] FAILED: {err}");
                return ExitCode::FAILURE;
            }
        }
    }

    if run_all || cli.scenario == "chunk-pipeline" {
        match bench_chunk_pipeline(&mut sys, pid).await {
            Ok(res) => {
                println!(
                    "[chunk-pipeline] chunks={} total={:.1}ms throughput={:.2} chunks/s (init={:.2}/s shift={:.2}/s) latency p50={:.1}ms p95={:.1}ms p99={:.1}ms | rss={:.1}MB",
                    res.total_chunks,
                    res.total_ms,
                    res.chunks_per_sec,
                    res.initial_chunks_per_sec,
                    res.shift_chunks_per_sec,
                    res.chunk_latency.p50_ms,
                    res.chunk_latency.p95_ms,
                    res.chunk_latency.p99_ms,
                    res.rss_mb
                );
                report.chunk_pipeline = Some(res);
            }
            Err(err) => {
                eprintln!("[chunk-pipeline] FAILED: {err}");
                return ExitCode::FAILURE;
            }
        }
    }

    if run_all || cli.scenario == "bot-load" {
        match bench_bot_load(cli.bots, cli.ticks, &mut sys, pid).await {
            Ok(res) => {
                println!(
                    "[bot-load] bots={} login={:.1}ms pkts={} MSPT mean={:.3}ms p50={:.3}ms p95={:.3}ms p99={:.3}ms max={:.3}ms >50ms={:.1}% TPS={:.2} | rss={:.1}->{:.1}MB ({:.2}MB/bot)",
                    res.bot_count,
                    res.login_ms,
                    res.packets_sent,
                    res.mspt.mean_ms,
                    res.mspt.p50_ms,
                    res.mspt.p95_ms,
                    res.mspt.p99_ms,
                    res.mspt.max_ms,
                    res.mspt.over_50ms_pct,
                    res.mspt.effective_tps,
                    res.rss_before_mb,
                    res.rss_after_mb,
                    res.rss_delta_per_bot_mb
                );
                report.bot_load = Some(res);
            }
            Err(err) => {
                eprintln!("[bot-load] FAILED: {err}");
                return ExitCode::FAILURE;
            }
        }
    }

    if run_all || cli.scenario == "anticheat" {
        let res = bench_anticheat();
        println!(
            "[anticheat] iters={} move={:.1}ns/op combat={:.1}ns/op block={:.1}ns/op burst={:.1}ns/op | vanilla_fp={} exploits_rejected={}/3",
            res.iterations,
            res.movement_ns_per_op,
            res.combat_ns_per_op,
            res.block_ns_per_op,
            res.packet_burst_ns_per_op,
            res.vanilla_trace_false_positives,
            res.exploit_samples_rejected
        );
        report.anticheat = Some(res);
    }

    if let Some(output_path) = cli.output {
        if let Some(parent) = output_path.parent()
            && let Err(err) = std::fs::create_dir_all(parent)
        {
            eprintln!("Failed to create output directory: {err}");
            return ExitCode::FAILURE;
        }
        match serde_json::to_string_pretty(&report) {
            Ok(json) => {
                if let Err(err) = std::fs::write(&output_path, json) {
                    eprintln!("Failed to write JSON report to {}: {err}", output_path.display());
                    return ExitCode::FAILURE;
                }
                println!("Wrote JSON benchmark report to {}", output_path.display());
            }
            Err(err) => {
                eprintln!("Failed to serialize benchmark report: {err}");
                return ExitCode::FAILURE;
            }
        }
    }

    ExitCode::SUCCESS
}
