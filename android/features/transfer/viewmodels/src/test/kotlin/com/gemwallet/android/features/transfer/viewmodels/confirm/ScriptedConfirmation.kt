package com.gemwallet.android.features.transfer.viewmodels.confirm

import com.gemwallet.android.testkit.mockGemConfirmSnapshot
import uniffi.NoHandle
import uniffi.gemstone.AssetId
import uniffi.gemstone.GemConfirmAction
import uniffi.gemstone.GemConfirmSnapshot
import uniffi.gemstone.GemConfirmation
import uniffi.gemstone.GemNetworkFeeChange
import uniffi.gemstone.GemSubmitOutcome

class ScriptedConfirmation(
    var isSubmitPrepared: Boolean = true,
    var send: suspend () -> GemSubmitOutcome = { GemSubmitOutcome.Skipped },
    var answer: suspend (revision: ULong) -> GemConfirmSnapshot = { mockGemConfirmSnapshot(action = GemConfirmAction.EXECUTE) },
) : GemConfirmation(NoHandle) {

    sealed interface Call {
        data class ChangeFee(val change: GemNetworkFeeChange) : Call
        data class SelectPaymentAsset(val assetId: AssetId) : Call
        data object Reload : Call
        data object Refresh : Call
        data class Preload(val revision: ULong) : Call
        data class Load(val revision: ULong) : Call
        data class SheetShown(val revision: ULong) : Call
        data class PrepareSubmit(val revision: ULong) : Call
        data object CancelSubmit : Call
        data object Submit : Call
    }

    val calls = mutableListOf<Call>()
    private var current = mockGemConfirmSnapshot(revision = 1u)

    override fun snapshot() = current

    override fun changeFee(change: GemNetworkFeeChange) = request(Call.ChangeFee(change))

    override fun selectPaymentAsset(assetId: AssetId) = request(Call.SelectPaymentAsset(assetId))

    override fun reload() = request(Call.Reload)

    override fun refresh() = request(Call.Refresh)

    override suspend fun preload(revision: ULong) {
        calls += Call.Preload(revision)
    }

    override suspend fun load(revision: ULong) {
        calls += Call.Load(revision)
        current = answer(revision).copy(revision = revision)
    }

    override fun sheetShown(revision: ULong) {
        calls += Call.SheetShown(revision)
        current = current.copy(viewState = current.viewState.copy(sheet = null))
    }

    override fun prepareSubmit(revision: ULong): Boolean {
        calls += Call.PrepareSubmit(revision)
        if (isSubmitPrepared) current = current.copy(isSending = true, action = null)
        return isSubmitPrepared
    }

    override fun cancelSubmit() {
        calls += Call.CancelSubmit
        finishSend(GemConfirmAction.EXECUTE)
    }

    override suspend fun submit(): GemSubmitOutcome {
        calls += Call.Submit
        val outcome = send()
        finishSend(
            action = when (outcome) {
                is GemSubmitOutcome.Done, is GemSubmitOutcome.PartialBroadcast -> null
                is GemSubmitOutcome.Failed, GemSubmitOutcome.Cancelled, GemSubmitOutcome.Skipped -> GemConfirmAction.EXECUTE
            },
        )
        return outcome
    }

    private fun request(call: Call) {
        calls += call
        current = current.copy(revision = current.revision + 1u, action = null)
    }

    private fun finishSend(action: GemConfirmAction?) {
        current = current.copy(isSending = false, action = action)
    }
}
