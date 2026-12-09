// The same screen as bench/list10k.twl: 10,000 rows, each a checkbox and a
// title, in a lazily built list, with a count of the ticked rows on top.
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

/// Tells the benchmark when the first frame with content is drawn
/// (Android `Fully drawn`, iOS "Bench: content in N ms").
void contentDrawn() {
  WidgetsBinding.instance.addPostFrameCallback((_) {
    const MethodChannel('bench').invokeMethod('contentDrawn');
  });
}

void main() {
  runApp(const BigListApp());
  contentDrawn();
}

class Order {
  Order(this.id, this.title);
  final int id;
  final String title;
  bool done = false;
}

List<Order> makeRows(int n) =>
    [for (var i = 0; i < n; i++) Order(i, 'Row $i: order #${i * 7 + 1000}')];

class BigListApp extends StatelessWidget {
  const BigListApp({super.key});

  @override
  Widget build(BuildContext context) =>
      const MaterialApp(title: 'BigList', home: BigList());
}

class BigList extends StatefulWidget {
  const BigList({super.key});

  @override
  State<BigList> createState() => _BigListState();
}

class _BigListState extends State<BigList> {
  final rows = makeRows(10000);

  @override
  Widget build(BuildContext context) {
    final finished = rows.where((r) => r.done).length;
    return Scaffold(
      appBar: AppBar(
        title: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Text('10,000 rows'),
            Text('$finished done', style: Theme.of(context).textTheme.bodySmall),
          ],
        ),
      ),
      body: ListView.builder(
        itemCount: rows.length,
        itemBuilder: (context, i) {
          final row = rows[i];
          return Padding(
            padding: const EdgeInsets.all(12),
            child: Row(
              spacing: 12,
              children: [
                Checkbox(
                  value: row.done,
                  onChanged: (v) => setState(() => row.done = v ?? false),
                ),
                Text(row.title),
              ],
            ),
          );
        },
      ),
    );
  }
}
