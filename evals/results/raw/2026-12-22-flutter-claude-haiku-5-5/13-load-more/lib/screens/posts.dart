import 'package:material_ui/material_ui.dart';

import '../api.dart';

class Posts extends StatefulWidget {
  const Posts({super.key, this.api});

  /// Optional API client; tests inject one. Defaults to a live [BlogApi].
  final BlogApi? api;

  @override
  State<Posts> createState() => _PostsState();
}

class _PostsState extends State<Posts> {
  late final BlogApi _api;
  final List<Post> _posts = [];
  int _lastPage = 0;
  bool _hasMore = true;
  bool _loading = false;
  bool _failed = false;

  @override
  void initState() {
    super.initState();
    _api = widget.api ?? BlogApi();
    _loadNextPage();
  }

  @override
  void dispose() {
    if (widget.api == null) {
      _api.close();
    }
    super.dispose();
  }

  Future<void> _loadNextPage() async {
    if (_loading || !_hasMore) return;
    setState(() {
      _loading = true;
      _failed = false;
    });
    try {
      final page = await _api.fetchPosts(page: _lastPage + 1);
      if (!mounted) return;
      setState(() {
        _posts.addAll(page.posts);
        _lastPage++;
        _hasMore = page.hasMore;
      });
    } catch (_) {
      if (!mounted) return;
      setState(() => _failed = true);
    } finally {
      if (mounted) {
        setState(() => _loading = false);
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Posts')),
      body: _buildBody(),
    );
  }

  Widget _buildBody() {
    if (_posts.isEmpty && _loading) {
      return const Center(child: CircularProgressIndicator());
    }
    if (_posts.isEmpty && _failed) {
      return Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            const Text("Couldn't load posts."),
            const SizedBox(height: 8),
            ElevatedButton(
              onPressed: _loadNextPage,
              child: const Text('Try again'),
            ),
          ],
        ),
      );
    }
    return ListView.builder(
      itemCount: _posts.length + 1,
      itemBuilder: (context, index) {
        if (index < _posts.length) {
          return ListTile(title: Text(_posts[index].title));
        }
        return _buildFooter();
      },
    );
  }

  Widget _buildFooter() {
    if (_loading) {
      return const Padding(
        padding: EdgeInsets.all(16),
        child: Center(child: CircularProgressIndicator()),
      );
    }
    if (!_hasMore) {
      return const Padding(
        padding: EdgeInsets.all(16),
        child: Center(child: Text("That's everything")),
      );
    }
    return Padding(
      padding: const EdgeInsets.all(16),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (_failed) ...[
            const Text("Couldn't load more posts."),
            const SizedBox(height: 8),
          ],
          ElevatedButton(
            onPressed: _loadNextPage,
            child: const Text('Load more'),
          ),
        ],
      ),
    );
  }
}
