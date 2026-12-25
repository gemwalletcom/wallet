package com.gemwallet.android.ui.integration

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.gemwallet.android.ext.toGem
import com.gemwallet.android.testkit.mockAsset
import com.gemwallet.android.testkit.mockGemProviderRow
import com.gemwallet.android.testkit.mockSwapProviderData
import com.gemwallet.android.testkit.mockSwapQuote
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.swap.SwapDetailsBottomSheet
import com.gemwallet.android.ui.theme.WalletTheme
import com.wallet.core.primitives.Currency
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.gemstone.GemProviderKind
import uniffi.gemstone.GemSwapDetails
import uniffi.gemstone.GemSwapErrorDisplay
import uniffi.gemstone.GemSwapQuotesState
import uniffi.gemstone.SwapProvider
import uniffi.gemstone.swapQuoteDetails

@RunWith(AndroidJUnit4::class)
class SwapDetailsBottomSheetTest {
    @get:Rule
    val composeRule = createComposeRule()

    private val context = ApplicationProvider.getApplicationContext<Context>()
    private val details = swapQuoteDetails(
        mockSwapQuote(providerData = mockSwapProviderData(provider = SwapProvider.UNISWAP_V3)),
        mockAsset().toGem(),
        mockAsset().toGem(),
        null,
        null,
        Currency.USD.toGem(),
    )
    private var quotesState by mutableStateOf<GemSwapQuotesState>(GemSwapQuotesState.Quotes)
    private var shownDetails by mutableStateOf<GemSwapDetails?>(details)

    @Test
    fun aFailedRefreshShowsItsErrorInTheOpenSheet() {
        composeRule.setContent {
            WalletTheme {
                SwapDetailsBottomSheet(isVisible = true, details = shownDetails, quotesState = quotesState, onDismiss = {})
            }
        }
        composeRule.onNodeWithText("Uniswap").assertIsDisplayed()

        quotesState = GemSwapQuotesState.Failed(GemSwapErrorDisplay.NoQuote)
        shownDetails = null

        composeRule.onNodeWithText(context.getString(R.string.errors_swap_no_quote_available)).assertIsDisplayed()

        quotesState = GemSwapQuotesState.Quotes
        shownDetails = details

        composeRule.onNodeWithText("Uniswap").assertIsDisplayed()
    }

    @Test
    fun detailsShowTheChosenProviderAndPickingAnotherKeepsDetailsOpen() {
        var selected: SwapProvider? = null
        var isConfirmed = false
        val providers = listOf(
            mockGemProviderRow(kind = GemProviderKind.Swap(SwapProvider.UNISWAP_V3), name = "Uniswap", isSelected = true),
            mockGemProviderRow(kind = GemProviderKind.Swap(SwapProvider.JUPITER), name = "Jupiter"),
        )
        composeRule.setContent {
            WalletTheme {
                SwapDetailsBottomSheet(
                    isVisible = true,
                    details = details,
                    onDismiss = {},
                    providers = providers,
                    isProviderSelectable = true,
                    onProviderSelect = { selected = it },
                    onConfirm = { isConfirmed = true },
                )
            }
        }
        composeRule.onNodeWithText("Jupiter").assertDoesNotExist()

        composeRule.onNodeWithText("Uniswap").performClick()
        composeRule.onNodeWithContentDescription(context.getString(R.string.common_done)).assertDoesNotExist()
        composeRule.onNodeWithText("Jupiter").performClick()

        assertEquals(SwapProvider.JUPITER, selected)
        assertFalse(isConfirmed)
        composeRule.onNodeWithText("Jupiter").assertDoesNotExist()
        composeRule.onNodeWithText(context.getString(R.string.common_details)).assertIsDisplayed()

        composeRule.onNodeWithContentDescription(context.getString(R.string.common_done)).performClick()
        assertTrue(isConfirmed)
    }

    @Test
    fun backFromProvidersReturnsToDetails() {
        composeRule.setContent {
            WalletTheme {
                SwapDetailsBottomSheet(
                    isVisible = true,
                    details = details,
                    onDismiss = {},
                    providers = listOf(mockGemProviderRow(kind = GemProviderKind.Swap(SwapProvider.JUPITER), name = "Jupiter")),
                    isProviderSelectable = true,
                    onProviderSelect = {},
                )
            }
        }
        composeRule.onNodeWithText("Uniswap").performClick()
        composeRule.onNodeWithText(context.getString(R.string.buy_providers_title)).assertIsDisplayed()

        composeRule.onNodeWithContentDescription(context.getString(R.string.common_back)).performClick()

        composeRule.onNodeWithText("Jupiter").assertDoesNotExist()
        composeRule.onNodeWithText(context.getString(R.string.common_details)).assertIsDisplayed()
    }
}
