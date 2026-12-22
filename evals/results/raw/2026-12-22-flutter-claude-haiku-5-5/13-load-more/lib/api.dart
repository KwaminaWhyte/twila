import 'dart:convert';

import 'package:http/http.dart' as http;

class Post {
  const Post({required this.id, required this.title});

  factory Post.fromJson(Map<String, dynamic> json) {
    return Post(id: json['id'] as int, title: json['title'] as String);
  }

  final int id;
  final String title;
}

class PostsPage {
  const PostsPage({required this.posts, required this.hasMore});

  factory PostsPage.fromJson(Map<String, dynamic> json) {
    final rawPosts = json['posts'] as List<dynamic>;
    return PostsPage(
      posts: rawPosts
          .map((raw) => Post.fromJson(raw as Map<String, dynamic>))
          .toList(),
      hasMore: json['hasMore'] as bool,
    );
  }

  final List<Post> posts;
  final bool hasMore;
}

class BlogApi {
  BlogApi({http.Client? client}) : _client = client ?? http.Client();

  final http.Client _client;

  /// Fetches one page of posts: GET https://api.example.com/posts?page=N
  Future<PostsPage> fetchPosts({required int page}) async {
    final uri = Uri.https('api.example.com', '/posts', {'page': '$page'});
    final response = await _client.get(uri);
    if (response.statusCode != 200) {
      throw Exception('Request failed with status ${response.statusCode}');
    }
    return PostsPage.fromJson(
      jsonDecode(response.body) as Map<String, dynamic>,
    );
  }

  void close() => _client.close();
}
