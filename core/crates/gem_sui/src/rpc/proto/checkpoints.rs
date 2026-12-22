use super::{ExecutedTransaction, FieldMask};
use gem_encoding::protobuf::{proto_decode, proto_encode};

#[derive(Clone, Debug, Default)]
pub struct GetCheckpointRequest {
    pub sequence_number: Option<u64>,
    pub read_mask: Option<FieldMask>,
}

impl GetCheckpointRequest {
    pub fn by_sequence_number(sequence_number: u64) -> Self {
        Self {
            sequence_number: Some(sequence_number),
            read_mask: None,
        }
    }
}

proto_encode!(GetCheckpointRequest {
    1 => sequence_number: optional_varint_u64,
    3 => read_mask: optional_message,
});

#[derive(Clone, Debug, Default)]
pub struct GetCheckpointResponse {
    pub checkpoint: Option<Checkpoint>,
}

proto_decode!(GetCheckpointResponse {
    1 => checkpoint: optional_message,
});

#[derive(Clone, Debug, Default)]
pub struct Checkpoint {
    pub transactions: Vec<ExecutedTransaction>,
}

proto_decode!(Checkpoint {
    6 => transactions: repeated_message,
});

#[cfg(test)]
mod tests {
    use super::*;
    use gem_encoding::protobuf::MessageDecode;
    use primitives::hex;

    #[test]
    fn test_checkpoint_response_wire_bytes_decode() {
        let response = hex::decode("0a0e32050a0374783132050a03747832").unwrap();
        let checkpoint = GetCheckpointResponse::decode(&response).unwrap().checkpoint.unwrap();
        let digests: Vec<_> = checkpoint.transactions.iter().map(|transaction| transaction.digest.as_deref()).collect();

        assert_eq!(digests, vec![Some("tx1"), Some("tx2")]);
    }
}
