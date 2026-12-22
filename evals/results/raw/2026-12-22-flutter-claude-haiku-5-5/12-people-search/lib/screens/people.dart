import 'package:material_ui/material_ui.dart';

import '../api.dart';

class People extends StatefulWidget {
  const People({super.key, this.loadPeople = fetchPeople});

  /// Supplies the list of people. Defaults to the real API call.
  final Future<List<Person>> Function() loadPeople;

  @override
  State<People> createState() => _PeopleState();
}

class _PeopleState extends State<People> {
  late Future<List<Person>> _people;
  String _query = '';

  @override
  void initState() {
    super.initState();
    _people = widget.loadPeople();
  }

  List<Person> _filter(List<Person> people) {
    final query = _query.trim().toLowerCase();
    if (query.isEmpty) return people;
    return people
        .where((person) => person.name.toLowerCase().contains(query))
        .toList();
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('People')),
      body: FutureBuilder<List<Person>>(
        future: _people,
        builder: (context, snapshot) {
          if (snapshot.connectionState != ConnectionState.done) {
            return const Center(child: CircularProgressIndicator());
          }
          if (snapshot.hasError) {
            return Center(child: Text('Could not load people'));
          }

          final visible = _filter(snapshot.data ?? const <Person>[]);

          return Column(
            children: [
              Padding(
                padding: const EdgeInsets.all(12),
                child: TextField(
                  decoration: const InputDecoration(
                    hintText: 'Search people',
                    prefixIcon: Icon(Icons.search),
                    border: OutlineInputBorder(),
                  ),
                  onChanged: (value) => setState(() => _query = value),
                ),
              ),
              Expanded(
                child: visible.isEmpty
                    ? const Center(child: Text('No one matches'))
                    : ListView.builder(
                        itemCount: visible.length,
                        itemBuilder: (context, index) {
                          final person = visible[index];
                          return ListTile(
                            title: Text(person.name),
                            subtitle: Text(person.team),
                          );
                        },
                      ),
              ),
            ],
          );
        },
      ),
    );
  }
}
