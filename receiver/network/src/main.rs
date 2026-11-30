pub mod config;
pub mod types;

use anyhow::Context;
use shared::{
	self, init_logging,
	parser::MessageParser,
	queue::{MessageQueue, QueueMessage},
	usage,
};
use std::{
	io::Read,
	net::{Ipv4Addr, SocketAddrV4, TcpListener, UdpSocket},
	sync::Arc,
};
use tracing::{debug, error, info};

use crate::types::Protocol;

const MAX_PACKET_SIZE: usize = 67 * 1024;

fn main() {
	init_logging();

	let conf_file = match usage() {
		Ok(file) => file,
		Err(e) => {
			error!(%e);
			return;
		}
	};

	let r_conf: anyhow::Result<types::Config> = shared::load_config(conf_file);
	let conf = match r_conf {
		Ok(c) => Arc::new(c.config),
		Err(e) => {
			error!("{:#?}", e);
			return;
		}
	};

	info!(message="starting", name=%conf.name);
	let queue = Arc::new(MessageQueue::new());
	let parser = Arc::new(MessageParser::new(
		queue.clone(),
		conf.queue.clone(),
		conf.parser.clone(),
	));
	parser.run();

	let conf_recv = &conf.listen;
	let res = match conf_recv.kind {
		Protocol::UDP => start_udp_listener(conf_recv, queue.clone()),
		Protocol::TCP => start_tcp_listener(conf_recv, queue.clone()),
	};

	if let Err(e) = res {
		error!("{:#?}", e);
	}
}

fn start_udp_listener(
	conf: &types::Server,
	queue: Arc<shared::queue::MessageQueue>,
) -> anyhow::Result<()> {
	let socket = UdpSocket::bind(conf.get_address())
		.with_context(|| format!("binding to {}", conf.get_address()))?;
	let mut buffer: [u8; MAX_PACKET_SIZE] = [0; MAX_PACKET_SIZE];
	info!(message="listener started", prococol="UDP", address=%conf.address, port=%conf.port);

	loop {
		let (b_recv, src_addr) = socket.recv_from(&mut buffer)?;
		let data = String::from_utf8_lossy(&buffer[..b_recv]);
		debug!(message="data received", src_addr=%src_addr, size=b_recv, data=%data);
		queue.push(QueueMessage::from_string(data.as_ref()));
	}
}

fn start_tcp_listener(
	conf: &types::Server,
	queue: Arc<shared::queue::MessageQueue>,
) -> anyhow::Result<()> {
	let socket = TcpListener::bind(conf.get_address())
		.with_context(|| format!("binding to {}", conf.get_address()))?;
	let mut buffer: [u8; MAX_PACKET_SIZE] = [0; MAX_PACKET_SIZE];
	info!(message="listener started", prococol="TCP", address=%conf.address, port=%conf.port);

	for stream in socket.incoming() {
		match stream {
			Ok(mut stream) => {
				let b_recv = match stream.read(&mut buffer) {
					Ok(size) => size,
					Err(e) => {
						error!("{}", e);
						0
					}
				};
				let src_addr = match stream.peer_addr() {
					Ok(a) => a,
					Err(e) => {
						error!("{}", e);
						std::net::SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(0, 0, 0, 0), 0))
					}
				};
				let data = String::from_utf8_lossy(&buffer[..b_recv]);
				debug!(message="data received", src_addr=%src_addr, size=b_recv, data=%data);
				queue.push(QueueMessage::from_string(data.as_ref()));
			}
			Err(e) => error!("failed to establish a connection: {}", e),
		};
	}
	Ok(())
}
