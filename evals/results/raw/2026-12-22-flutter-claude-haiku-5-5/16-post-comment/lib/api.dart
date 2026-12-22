import 'dart:convert';

import 'package:http/http.dart' as http;

const String _baseUrl = 'https://api.example.com';

class Comment {
  const Comment({required this.author, required this.text});

  final String author;
  final String text;

  factory Comment.fromJson(Map<String, dynamic> json) {
    return Comment(
      author: json['author'] as String,
      text: json['text'] as String,
    );
  }
}

/// Fetches the comments for [postId].
Future<List<Comment>> fetchComments(int postId) async {
  final response = await http.get(
    Uri.parse('$_baseUrl/posts/$postId/comments'),
  );
  if (response.statusCode != 200) {
    throw Exception('Failed to load comments (${response.statusCode})');
  }
  final List<dynamic> data = jsonDecode(response.body) as List<dynamic>;
  return data
      .map((item) => Comment.fromJson(item as Map<String, dynamic>))
      .toList();
}

/// Posts [text] as a new comment on [postId] and returns the saved comment.
Future<Comment> postComment(int postId, String text) async {
  final response = await http.post(
    Uri.parse('$_baseUrl/posts/$postId/comments'),
    headers: {'Content-Type': 'application/json'},
    body: jsonEncode({'text': text}),
  );
  if (response.statusCode < 200 || response.statusCode >= 300) {
    throw Exception('Failed to post comment (${response.statusCode})');
  }
  return Comment.fromJson(
    jsonDecode(response.body) as Map<String, dynamic>,
  );
}
