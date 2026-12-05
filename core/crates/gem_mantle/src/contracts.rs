use alloy_sol_types::sol;

sol! {
    interface IMantleGasPriceOracle {
        function tokenRatio() external view returns (uint256);
        function getOperatorFee(uint256 gasUsed) external view returns (uint256);
    }
}
