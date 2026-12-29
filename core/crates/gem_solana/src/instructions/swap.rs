use gem_encoding::borsh::{BorshDeserialize, BorshSerialize, DecodeError, Reader};

pub const JUPITER_ROUTE: &str = "route";
pub const JUPITER_ROUTE_V2: &str = "route_v2";
pub const JUPITER_SHARED_ACCOUNTS_ROUTE: &str = "shared_accounts_route";
pub const JUPITER_SHARED_ACCOUNTS_ROUTE_V2: &str = "shared_accounts_route_v2";
pub const ORCA_SWAP_V2: &str = "swap_v2";
pub const ORCA_TWO_HOP_SWAP_V2: &str = "two_hop_swap_v2";
pub const RAYDIUM_CLMM_SWAP_V2: &str = "swap_v2";
pub const RAYDIUM_CLMM_SWAP_ROUTER_BASE_IN: &str = "swap_router_base_in";
pub const RAYDIUM_CPMM_SWAP_BASE_INPUT: &str = "swap_base_input";
pub const RAYDIUM_AMM_SWAP_BASE_IN_V2: u8 = 16;
pub const PUMP_AMM_SELL_V2: &str = "sell_v2";
pub const PUMP_AMM_BUY_EXACT_QUOTE_IN_V2: &str = "buy_exact_quote_in_v2";
pub const METEORA_DAMM_V2_SWAP: &str = "swap";
pub const METEORA_DLMM_SWAP2: &str = "swap2";
pub const MAYAN_SWIFT_INIT_ORDER: &str = "init_order";
pub const MAYAN_MCTP_INIT_BRIDGE_LEDGER: &str = "init_bridge_ledger_gasless";
pub const MAYAN_MCTP_INIT_ORDER_LEDGER: &str = "init_order_ledger_gasless";
pub const MAYAN_FAST_MCTP_INIT_BRIDGE_LEDGER: &str = "init_bridge_ledger";
pub const MAYAN_FAST_MCTP_INIT_ORDER_LEDGER: &str = "init_order_ledger";

pub struct SwapAmounts {
    pub amount_in: u64,
    pub minimum_out: u64,
}

impl BorshSerialize for SwapAmounts {
    fn serialize(&self, writer: &mut Vec<u8>) {
        self.amount_in.serialize(writer);
        self.minimum_out.serialize(writer);
    }
}

impl BorshDeserialize for SwapAmounts {
    fn deserialize_reader(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
        Ok(Self {
            amount_in: reader.read()?,
            minimum_out: reader.read()?,
        })
    }
}
