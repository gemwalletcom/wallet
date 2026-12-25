// Copyright (c). Gem Wallet. All rights reserved.

import Components
import PrimitivesComponents
import Store
import Style
import SwiftUI

public struct ReceiveScene: View {
    @State private var model: ReceiveSceneViewModel

    public init(model: ReceiveSceneViewModel) {
        _model = State(initialValue: model)
    }

    public var body: some View {
        content
            .onChangeBindQuery(model.assetQuery, action: model.onChangeAssetData)
            .task { await model.updateAsset() }
    }

    private var content: some View {
        VStack(spacing: .large) {
            GeometryReader { geometry in
                ScrollView {
                    VStack {
                        VStack(spacing: .medium) {
                            AssetPreviewView(model: model.assetState.asset)

                            Button(action: model.onCopyAddress) {
                                VStack(spacing: .medium) {
                                    VStack {
                                        if let image = model.renderedImage {
                                            qrCodeView(image: image)
                                        } else {
                                            LoadingView()
                                        }
                                    }
                                    .frame(size: model.qrSize)

                                    Text(model.address.preventingHyphenation)
                                        .multilineTextAlignment(.center)
                                        .textStyle(TextStyle(font: .subheadline, color: Colors.secondaryText, fontWeight: .medium))
                                        .fixedSize(horizontal: false, vertical: true)
                                        .frame(maxWidth: model.qrSize)
                                        .accessibilityIdentifier(model.address)
                                }
                            }
                            .buttonStyle(.scale)
                            .padding(.medium)
                            .background(
                                RoundedRectangle(cornerRadius: .medium)
                                    .fill(Colors.listStyleColor)
                                    .shadow(color: Color.black.opacity(.opacity25), radius: Sizing.shadow.radius, x: .zero, y: Sizing.shadow.yOffset),
                            )
                        }
                        Text(.init(model.warningMessage))
                            .textStyle(.subHeadline)
                            .multilineTextAlignment(.center)
                            .padding(.top, .small)
                            .frame(maxWidth: model.qrSize + .extraLarge)
                    }
                    .frame(maxWidth: .scene.button.maxWidth)
                    .frame(maxWidth: .infinity, minHeight: geometry.size.height)
                }
                .scrollBounceBehavior(.basedOnSize)
            }

            if model.showNetworkSelector {
                Button(action: model.onSelectNetwork) {
                    HStack {
                        ChainView(model: model.chainModel(for: model.asset.id))
                        Spacer()
                        Images.System.chevronRight
                    }
                }
                .buttonStyle(.listStyleColor(paddingVertical: .small, cornerRadius: .large, glassEffect: .disabled))
                .frame(maxWidth: .scene.button.maxWidth)
            }

            StateButton(
                text: model.copyTitle,
                image: Images.System.copy,
                action: model.onCopyAddress,
            )
            .frame(maxWidth: .scene.button.maxWidth)
        }
        .padding(.bottom, .scene.bottom)
        .frame(maxWidth: .infinity)
        .background(Colors.grayBackground)
        .navigationBarTitle(model.title)
        .toolbar {
            ToolbarItem(placement: .navigationBarTrailing) {
                Button(action: model.onShareSheet) {
                    Images.System.share
                }
            }
        }
        .sheet(item: $model.isPresentingSheet) { type in
            switch type {
            case .share:
                ShareSheet(activityItems: model.activityItems(qrImage: model.renderedImage))
            case .networkSelector:
                SelectableListNavigationStack(
                    model: model.networkSelectorModel,
                    onConfirm: model.onFinishNetworkSelection,
                    listContent: { assetId, _ in ChainView(model: model.chainModel(for: assetId)) },
                )
                .presentationDetents([.large])
            case .copy:
                EmptyView()
            }
        }
        .copyToast(
            copy: model.copy,
            isPresenting: $model.isPresentingCopyToast,
        )
        .alertSheet($model.isPresentingAlertMessage)
        .task(id: model.address) {
            await model.onLoadImage()
        }
        .task(id: model.asset.id) {
            await model.onChangeAsset()
        }
    }
}

// MARK: - UI Components

extension ReceiveScene {
    private func qrCodeView(image: UIImage) -> some View {
        Image(uiImage: image)
            .resizable()
            .scaledToFit()
            .padding(.extraSmall)
            .background(Color.white)
            .clipShape(RoundedRectangle(cornerRadius: .small))
    }
}
