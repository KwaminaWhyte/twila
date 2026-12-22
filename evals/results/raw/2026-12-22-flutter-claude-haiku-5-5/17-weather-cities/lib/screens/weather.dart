import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';

import '../api.dart';

const List<String> _cities = ['Accra', 'Kumasi', 'Tamale'];

/// Shows the weather for a city picked with one of the city buttons.
class Weather extends StatefulWidget {
  const Weather({super.key, this.client});

  /// Optional HTTP client, passed through to [fetchWeather].
  final http.Client? client;

  @override
  State<Weather> createState() => _WeatherState();
}

class _WeatherState extends State<Weather> {
  String _city = _cities.first;
  WeatherReport? _report;
  bool _loading = true;
  bool _failed = false;

  // Incremented for every request so that a slow, older response cannot
  // overwrite the result of a newer city selection.
  int _requestId = 0;

  @override
  void initState() {
    super.initState();
    _load(_city);
  }

  void _select(String city) {
    setState(() {
      _city = city;
      _report = null;
      _loading = true;
      _failed = false;
    });
    _load(city);
  }

  Future<void> _load(String city) async {
    final requestId = ++_requestId;
    try {
      final report = await fetchWeather(city, client: widget.client);
      if (!mounted || requestId != _requestId) return;
      setState(() {
        _report = report;
        _loading = false;
      });
    } catch (_) {
      if (!mounted || requestId != _requestId) return;
      setState(() {
        _failed = true;
        _loading = false;
      });
    }
  }

  Widget _buildResult(BuildContext context) {
    if (_loading) {
      return const CircularProgressIndicator();
    }
    if (_failed) {
      return Text(
        "Couldn't get the weather for $_city",
        textAlign: TextAlign.center,
        style: Theme.of(context).textTheme.titleMedium,
      );
    }
    final report = _report;
    if (report == null) {
      return const SizedBox.shrink();
    }
    final textTheme = Theme.of(context).textTheme;
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        Text('Weather in $_city', style: textTheme.titleLarge),
        const SizedBox(height: 8),
        Text('${report.temp}°', style: textTheme.displayLarge),
        const SizedBox(height: 8),
        Text(report.summary, style: textTheme.titleMedium),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: SafeArea(
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Column(
            children: [
              Expanded(child: Center(child: _buildResult(context))),
              Wrap(
                alignment: WrapAlignment.center,
                spacing: 12,
                runSpacing: 12,
                children: [
                  for (final city in _cities)
                    ElevatedButton(
                      onPressed: () => _select(city),
                      child: Text(city),
                    ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}
