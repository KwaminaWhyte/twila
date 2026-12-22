import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../api.dart';
import '../price_cache.dart';

/// Market prices. Shows the saved prices immediately, then refreshes from the
/// server. While the server is unreachable, the saved prices stay on screen
/// with an offline notice, and the app retries until the connection is back.
class Prices extends StatefulWidget {
  const Prices({super.key, this.fetch = fetchPrices});

  /// Loads the current prices from the server. Overridable for tests.
  final Future<List<PriceItem>> Function() fetch;

  @override
  State<Prices> createState() => _PricesState();
}

class _PricesState extends State<Prices> {
  static const Duration _retryInterval = Duration(seconds: 30);

  final PriceCache _cache = PriceCache();

  List<PriceItem> _items = const [];
  bool _loading = true;
  bool _offline = false;
  Timer? _retryTimer;

  @override
  void initState() {
    super.initState();
    _start();
  }

  @override
  void dispose() {
    _retryTimer?.cancel();
    super.dispose();
  }

  Future<void> _start() async {
    final cached = await _cache.load();
    if (!mounted) return;
    if (cached != null) {
      setState(() => _items = cached);
    }
    await _refresh();
  }

  Future<void> _refresh() async {
    _retryTimer?.cancel();
    try {
      final items = await widget.fetch();
      if (!mounted) return;
      setState(() {
        _items = items;
        _loading = false;
        _offline = false;
      });
      await _cache.save(items);
    } catch (error) {
      if (!mounted) return;
      final offline = isOfflineError(error);
      setState(() {
        _loading = false;
        if (offline) _offline = true;
      });
      if (offline) {
        _retryTimer = Timer(_retryInterval, _refresh);
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);

    return Scaffold(
      appBar: AppBar(title: const Text('Prices')),
      body: Column(
        children: [
          if (_offline)
            Container(
              width: double.infinity,
              color: theme.colorScheme.errorContainer,
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
              child: Text(
                'Offline: showing saved prices',
                style: TextStyle(color: theme.colorScheme.onErrorContainer),
              ),
            ),
          Expanded(child: _buildList()),
        ],
      ),
    );
  }

  Widget _buildList() {
    if (_items.isEmpty) {
      return Center(
        child: _loading
            ? const CircularProgressIndicator()
            : const Text('No prices yet'),
      );
    }
    return ListView.builder(
      itemCount: _items.length,
      itemBuilder: (context, index) {
        final price = _items[index];
        return ListTile(
          title: Text('${price.item}: ${price.price.toStringAsFixed(2)}'),
        );
      },
    );
  }
}
