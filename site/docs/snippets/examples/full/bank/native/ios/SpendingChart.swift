import Charts
import SwiftUI

/// `extern component SpendingChart` (bank.kn): a bar per day or week in
/// Swift Charts. Tapping a bar sends its index to `onPick`.
struct SpendingChartNative: SpendingChartComponent {
    @ObservedObject var props: SpendingChartProps
    @State private var picked: Int?

    init(props: SpendingChartProps) {
        self.props = props
    }

    private let ink = Color(red: 0.055, green: 0.078, blue: 0.125)
    private let gold = Color(red: 0.961, green: 0.718, blue: 0.137)

    var body: some View {
        let values = props.values
        let labels = props.labels
        Chart {
            ForEach(Array(values.enumerated()), id: \.offset) { i, v in
                // The index is the x value: labels repeat ("T", "S").
                BarMark(x: .value("Period", String(i)), y: .value("GHS", v))
                    .foregroundStyle(i == picked ? gold : ink)
                    .cornerRadius(6)
            }
        }
        .chartYAxis(.hidden)
        .chartXAxis {
            AxisMarks(values: values.indices.map(String.init)) { mark in
                AxisValueLabel {
                    if let s = mark.as(String.self), let i = Int(s), i < labels.count {
                        Text(labels[i])
                    }
                }
            }
        }
        .chartOverlay { proxy in
            GeometryReader { _ in
                Rectangle().fill(.clear).contentShape(Rectangle())
                    .onTapGesture { location in
                        guard let s: String = proxy.value(atX: location.x), let i = Int(s) else { return }
                        picked = i
                        props.onPick(i)
                    }
            }
        }
        .onChange(of: values) { picked = nil }
        .padding(.top, 8)
    }
}
