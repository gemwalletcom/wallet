use alloy_sol_types::sol;

sol! {
    interface V3SpokePoolInterface {
        struct V3RelayData {
            address depositor;
            address recipient;
            address exclusiveRelayer;
            address inputToken;
            address outputToken;
            uint256 inputAmount;
            uint256 outputAmount;
            uint256 originChainId;
            uint32 depositId;
            uint32 fillDeadline;
            uint32 exclusivityDeadline;
            bytes message;
        }

        event V3FundsDeposited(
            address inputToken,
            address outputToken,
            uint256 inputAmount,
            uint256 outputAmount,
            uint256 indexed destinationChainId,
            uint32 indexed depositId,
            uint32 quoteTimestamp,
            uint32 fillDeadline,
            uint32 exclusivityDeadline,
            address indexed depositor,
            address recipient,
            address exclusiveRelayer,
            bytes message
        );

        event FundsDeposited(
            bytes32 inputToken,
            bytes32 outputToken,
            uint256 inputAmount,
            uint256 outputAmount,
            uint256 indexed destinationChainId,
            uint256 indexed depositId,
            uint32 quoteTimestamp,
            uint32 fillDeadline,
            uint32 exclusivityDeadline,
            bytes32 indexed depositor,
            bytes32 recipient,
            bytes32 exclusiveRelayer,
            bytes message
        );

        event ExecutedRelayerRefundRoot(
            uint256 amountToReturn,
            uint256 indexed chainId,
            uint256[] refundAmounts,
            uint32 indexed rootBundleId,
            uint32 indexed leafId,
            address l2TokenAddress,
            address[] refundAddresses,
            bool deferredRefunds,
            address caller
        );

        function fillStatuses(bytes32 relayHash) external view returns (uint8);

        function depositV3(
            address depositor,
            address recipient,
            address inputToken,
            address outputToken,
            uint256 inputAmount,
            uint256 outputAmount,
            uint256 destinationChainId,
            address exclusiveRelayer,
            uint32 quoteTimestamp,
            uint32 fillDeadline,
            uint32 exclusivityDeadline,
            bytes calldata message
        ) external payable;

        function fillV3Relay(V3RelayData calldata relayData, uint256 repaymentChainId) external;
    }
}
