package com.gemwallet.android.features.transfer.viewmodels.confirm

import com.gemwallet.android.testkit.mockGemConfirmSnapshot
import uniffi.gemstone.AssetId
import uniffi.gemstone.GemConfirmAction
import uniffi.gemstone.GemConfirmFeeSelection
import uniffi.gemstone.GemConfirmSnapshot
import uniffi.gemstone.GemConfirmation
import uniffi.gemstone.GemSubmitOutcome
import uniffi.gemstone.NoHandle

class ScriptedConfirmation(
    var isSubmitPrepared: Boolean = true,
    var outcome: GemSubmitOutcome = GemSubmitOutcome.Skipped,
    var answer: suspend (revision: ULong) -> GemConfirmSnapshot = { mockGemConfirmSnapshot(action = GemConfirmAction.EXECUTE) },
) : GemConfirmation(NoHandle) {

    sealed interface Call {
        data class SelectFee(val selection: GemConfirmFeeSelection) : Call
        data class SelectFeeAsset(val assetId: AssetId) : Call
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

    override fun selectFee(selection: GemConfirmFeeSelection) = request(Call.SelectFee(selection))

    override fun selectFeeAsset(assetId: AssetId) = request(Call.SelectFeeAsset(assetId))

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
        finishSend()
    }

    override suspend fun submit(): GemSubmitOutcome {
        calls += Call.Submit
        finishSend()
        return outcome
    }

    private fun request(call: Call) {
        calls += call
        current = current.copy(revision = current.revision + 1u, action = null)
    }

    private fun finishSend() {
        current = current.copy(isSending = false, action = GemConfirmAction.EXECUTE)
    }
}
