import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';

import '../api.dart';

class Rates extends StatefulWidget {
  const Rates({super.key, this.client});

  /// Optional HTTP client, mainly so tests can stub the network.
  final http.Client? client;

  @override
  State<Rates> createState() => _RatesState();
}

class _RatesState extends State<Rates> {
  RatesResponse? _data;
  Object? _error;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    try {
      final data = await fetchRates(client: widget.client);
      if (!mounted) return;
      setState(() {
        _data = data;
        _error = null;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _error = e;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Rates')),
      body: _buildBody(),
    );
  }

  Widget _buildBody() {
    if (_data == null && _error == null) {
      return const Center(child: CircularProgressIndicator());
    }

    final data = _data;
    final List<Widget> children;
    if (data == null) {
      children = [
        const Padding(
          padding: EdgeInsets.all(16),
          child: Text('Could not load rates.'),
        ),
      ];
    } else {
      children = [
        Padding(
          padding: const EdgeInsets.all(16),
          child: Text('Updated ${data.updated}'),
        ),
        for (final r in data.rates)
          ListTile(
            title: Text('${r.code} ${r.rate.toStringAsFixed(2)}'),
          ),
      ];
    }

    // The ListView is always scrollable so pull-to-refresh works in every state.
    return RefreshIndicator(
      onRefresh: _load,
      child: ListView(children: children),
    );
  }
}
