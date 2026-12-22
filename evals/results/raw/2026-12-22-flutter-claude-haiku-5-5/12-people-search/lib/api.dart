import 'dart:convert';
import 'dart:io';

const String peopleUrl = 'https://api.example.com/people';

class Person {
  const Person({required this.id, required this.name, required this.team});

  factory Person.fromJson(Map<String, dynamic> json) {
    return Person(
      id: json['id'] as int,
      name: json['name'] as String,
      team: json['team'] as String,
    );
  }

  final int id;
  final String name;
  final String team;
}

/// Fetches `GET https://api.example.com/people` and parses the JSON array.
Future<List<Person>> fetchPeople() async {
  final client = HttpClient();
  try {
    final request = await client.getUrl(Uri.parse(peopleUrl));
    request.headers.set(HttpHeaders.acceptHeader, 'application/json');
    final response = await request.close();
    final body = await response.transform(utf8.decoder).join();
    if (response.statusCode != HttpStatus.ok) {
      throw HttpException(
        'Request failed with status ${response.statusCode}',
        uri: Uri.parse(peopleUrl),
      );
    }
    final data = jsonDecode(body) as List<dynamic>;
    return data
        .map((item) => Person.fromJson(item as Map<String, dynamic>))
        .toList();
  } finally {
    client.close();
  }
}
