use alloy_sol_types::sol;

sol! {
    interface Registry {
        function resolver(bytes32 node) external view returns (address);
    }

    interface L2Resolver {
        function addr(bytes32 node) external view returns (address);
    }
}
