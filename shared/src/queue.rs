use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use serde_json::Value;

#[derive(Debug, Clone)]
pub struct QueueMessage {
	// The Message to parse and process
	pub message: String,

	// Metadata
	pub metadata: Value,
}
impl QueueMessage {
	pub fn from_string(message: &str) -> Self {
		Self {
			message: message.to_owned(),
			metadata: Value::Null,
		}
	}

	pub fn with_data(message: &str, data: &Value) -> Self {
		Self {
			message: message.to_owned(),
			metadata: data.clone(),
		}
	}
}
impl Default for QueueMessage {
	fn default() -> QueueMessage {
		QueueMessage {
			message: "".to_string(),
			metadata: Value::Null,
		}
	}
}

pub struct MessageQueue {
	m: Mutex<VecDeque<QueueMessage>>,
	cv: Condvar,
}

impl MessageQueue {
	pub fn new() -> Self {
		Self {
			m: Mutex::new(VecDeque::new()),
			cv: Condvar::new(),
		}
	}
}

impl Default for MessageQueue {
	fn default() -> Self {
		Self::new()
	}
}

impl MessageQueue {
	pub fn push(&self, val: QueueMessage) {
		let s = val.clone();
		if !s.message.is_empty() {
			if let Ok(mut guard) = self.m.lock() {
				guard.push_back(val);
				self.cv.notify_one();
			}
		}
	}

	pub fn push_front(&self, val: QueueMessage) {
		if let Ok(mut guard) = self.m.lock() {
			guard.push_front(val);
			self.cv.notify_one();
		}
	}

	pub fn wait_for_message(&self, timeout: Duration) {
		self.cv
			.wait_timeout_while(self.m.lock().unwrap(), timeout, |queue| queue.is_empty())
			.ok();
	}

	pub fn pull(&self, timeout: Duration) -> Option<QueueMessage> {
		self.wait_for_message(timeout);
		if let Ok(mut guard) = self
			.cv
			.wait_while(self.m.lock().unwrap(), |queue| queue.is_empty())
		{
			guard.pop_front()
		} else {
			None
		}
	}

	pub fn pull_num(&self, num: usize) -> Vec<QueueMessage> {
		let mut values: Vec<QueueMessage> = Vec::new();
		if let Ok(mut guard) = self
			.cv
			.wait_while(self.m.lock().unwrap(), |queue| queue.is_empty())
		{
			let max = if num == 0 { guard.len() } else { num };
			while let Some(val) = guard.pop_front() {
				values.push(val);
				if values.len() >= max {
					break;
				}
			}
		}
		values
	}

	pub fn pull_all(&self) -> Vec<QueueMessage> {
		self.pull_num(0)
	}

	pub fn size(&self) -> usize {
		if let Ok(guard) = self.m.lock() {
			guard.len()
		} else {
			0
		}
	}
}
