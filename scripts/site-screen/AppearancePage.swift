import SwiftUI

struct AppearancePage: View {
    let chosen: Look
    @State private var isTinted = false
    @State private var size = "Medium"
    @State private var bars = 0
    @State private var jump = 0
    @State private var glass = 0.3

    var body: some View {
        Form {
            Section {
                LabeledContent("Appearance") { LookRow(chosen: chosen) }
                LabeledContent("Liquid Glass") { Slider(value: $glass).frame(width: 190) }
            }
            Section("Theme") {
                LabeledContent("Color") { AccentRow() }
                Picker("Text highlight color", selection: .constant(0)) { Text("Automatic").tag(0) }
                LabeledContent("Icon & widget style") { IconStyleRow() }
                Picker("Folder color", selection: .constant(0)) { Text("Automatic").tag(0) }
            }
            Section("Windows") {
                Picker("Sidebar icon size", selection: $size) { ForEach(["Small", "Medium", "Large"], id: \.self) { Text($0) } }
                Toggle("Tint window background with wallpaper color", isOn: $isTinted)
            }
            Section {
                Picker("Show scroll bars", selection: $bars) {
                    Text("Automatically based on mouse or trackpad").tag(0)
                    Text("When scrolling").tag(1)
                    Text("Always").tag(2)
                }
                .pickerStyle(.radioGroup)
                Picker("Click in the scroll bar to", selection: $jump) {
                    Text("Jump to the next page").tag(0)
                    Text("Jump to the spot that’s clicked").tag(1)
                }
                .pickerStyle(.radioGroup)
            }
        }
        .formStyle(.grouped)
        .scrollIndicators(.never)
    }
}

/// One choice with its name below it.
private struct Choice<Picture: View>: View {
    let name: String
    let isChosen: Bool
    let radius: CGFloat
    @ViewBuilder let picture: Picture

    var body: some View {
        VStack(spacing: 7) {
            picture
                .padding(3)
                .overlay {
                    if isChosen {
                        RoundedRectangle(cornerRadius: radius + 3, style: .continuous).strokeBorder(Color.accentColor, lineWidth: 3)
                    }
                }
            Text(name)
                .font(.system(size: 11, weight: isChosen ? .semibold : .regular))
                .foregroundStyle(isChosen ? .primary : .secondary)
        }
    }
}

struct LookRow: View {
    let chosen: Look

    var body: some View {
        HStack(spacing: 11) {
            ForEach(Look.allCases, id: \.self) { look in
                Choice(name: look.rawValue, isChosen: look == chosen, radius: Thumbnail.corner) { Thumbnail(look: look) }
            }
        }
        .padding(.vertical, 4)
    }
}

/// A small Mac with this very wallpaper, laid out like the picture in the real settings.
struct Thumbnail: View {
    let look: Look
    static let size = CGSize(width: 67, height: 44)
    static let corner: CGFloat = 6

    var body: some View {
        HStack(spacing: 0) {
            if look == .auto {
                half(dark: false, width: Self.size.width / 2)
                half(dark: true, width: Self.size.width / 2)
            } else {
                half(dark: look == .dark, width: Self.size.width)
            }
        }
        .clipShape(.rect(cornerRadius: Self.corner, style: .continuous))
        .overlay { RoundedRectangle(cornerRadius: Self.corner, style: .continuous).strokeBorder(.white.opacity(0.18), lineWidth: 0.5) }
        .shadow(color: .black.opacity(0.18), radius: 1, y: 0.5)
    }

    private func half(dark: Bool, width: CGFloat) -> some View {
        TinyMac(dark: dark, windowAt: look == .auto ? 5.5 : 16)
            .frame(width: Self.size.width, height: Self.size.height)
            .frame(width: width, alignment: .leading)
            .clipped()
    }
}

private struct TinyMac: View {
    let dark: Bool
    let windowAt: CGFloat

    var body: some View {
        ZStack(alignment: .topLeading) {
            Image(nsImage: Pictures.wall(dark: dark))
                .resizable()
                .interpolation(.high)
                .aspectRatio(contentMode: .fill)
                .frame(width: 80, height: 52)
                .offset(x: -9, y: -7)
            Image(systemName: "apple.logo")
                .font(.system(size: 3.6))
                .foregroundStyle(.white)
                .frame(width: 7.5, height: 5)
                .background(.white.opacity(0.26), in: .capsule)
                .offset(x: 1.2, y: 1.6)
            menu.offset(x: 1.5, y: 7.6)
            window.offset(x: windowAt, y: 23.6)
        }
        .frame(width: 67, height: 44, alignment: .topLeading)
        .clipped()
    }

    private var menu: some View {
        RoundedRectangle(cornerRadius: 2.6, style: .continuous)
            .fill(dark ? Color.hex(0x1C2B49).opacity(0.94) : Color.hex(0xE9F1FA).opacity(0.92))
            .strokeBorder(.white.opacity(dark ? 0.14 : 0.6), lineWidth: 0.4)
            .frame(width: 38, height: 13)
            .overlay {
                RoundedRectangle(cornerRadius: 1.5, style: .continuous).fill(Color.accentColor).padding(.horizontal, 2).frame(height: 5)
            }
            .shadow(color: .black.opacity(0.2), radius: 1, y: 0.5)
    }

    private var window: some View {
        RoundedRectangle(cornerRadius: 7, style: .continuous)
            .fill(dark ? Color.hex(0x1E1F22) : Color.hex(0xF7F7F9))
            .strokeBorder(dark ? Color.white.opacity(0.16) : .white, lineWidth: 0.5)
            .frame(width: 70, height: 40)
            .overlay(alignment: .topLeading) {
                HStack(spacing: 4) {
                    ForEach([0xFF736A, 0xFEBC2E, 0x19C332], id: \.self) { Circle().fill(Color.hex(UInt32($0))).frame(width: 6, height: 6) }
                }
                .offset(x: 9, y: 9)
            }
            .shadow(color: .black.opacity(0.28), radius: 2, y: 0.5)
    }
}

struct AccentRow: View {
    private let colors: [NSColor] = [
        .systemBlue, .systemPurple, .systemPink, .systemRed, .systemOrange, .systemYellow, .systemGreen, .systemGray,
    ]
    private static let side: CGFloat = 16

    var body: some View {
        HStack(spacing: 8) {
            Circle()
                .fill(AngularGradient(colors: [.red, .orange, .yellow, .green, .blue, .purple, .pink, .red], center: .center))
                .overlay { Circle().fill(.white).frame(width: 6, height: 6) }
                .frame(width: Self.side, height: Self.side)
            ForEach(colors, id: \.self) { Circle().fill(Color(nsColor: $0)).frame(width: Self.side, height: Self.side) }
        }
        .overlay { Capsule().strokeBorder(.clear) }
        .padding(.bottom, 15)
        .overlay(alignment: .bottomLeading) {
            Text("Multicolor").font(.system(size: 11)).foregroundStyle(.secondary).fixedSize().offset(x: -20)
        }
        .padding(.top, 3)
    }
}

struct IconStyleRow: View {
    private let styles = [("Default", "RegularLight"), ("Dark", "RegularDark"), ("Clear", "ClearLight"), ("Tinted", "TintedLight")]
    private static let side: CGFloat = 40

    var body: some View {
        HStack(spacing: 13) {
            ForEach(styles, id: \.0) { name, theme in
                Choice(name: name, isChosen: name == "Default", radius: 9.5) {
                    Image(nsImage: Pictures.sample(theme))
                        .resizable()
                        .interpolation(.high)
                        .frame(width: Self.side * 1.24, height: Self.side * 1.24)
                        .frame(width: Self.side, height: Self.side)
                }
            }
        }
        .padding(.vertical, 4)
    }
}

extension Color {
    static func hex(_ value: UInt32) -> Color {
        Color(red: Double(value >> 16 & 255) / 255, green: Double(value >> 8 & 255) / 255, blue: Double(value & 255) / 255)
    }
}
