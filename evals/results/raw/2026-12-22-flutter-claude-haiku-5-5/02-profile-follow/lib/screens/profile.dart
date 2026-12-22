import 'package:material_ui/material_ui.dart';

/// Profile screen for Ama Mensah, with a Follow / Following toggle.
class Profile extends StatefulWidget {
  const Profile({super.key});

  @override
  State<Profile> createState() => _ProfileState();
}

class _ProfileState extends State<Profile> {
  static const int _baseFollowers = 120;

  bool _isFollowing = false;

  void _toggleFollow() {
    setState(() {
      _isFollowing = !_isFollowing;
    });
  }

  @override
  Widget build(BuildContext context) {
    final int followers = _isFollowing ? _baseFollowers + 1 : _baseFollowers;

    return Scaffold(
      appBar: AppBar(title: const Text('Profile')),
      body: Center(
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              ClipOval(
                child: Image.network(
                  'https://picsum.photos/id/64/200',
                  width: 120,
                  height: 120,
                  fit: BoxFit.cover,
                  semanticLabel: 'Photo of Ama Mensah',
                ),
              ),
              const SizedBox(height: 16),
              Semantics(
                header: true,
                child: Text(
                  'Ama Mensah',
                  style: Theme.of(context).textTheme.headlineSmall,
                ),
              ),
              const SizedBox(height: 4),
              Text(
                'Product designer in Accra',
                style: Theme.of(context).textTheme.bodyMedium,
              ),
              const SizedBox(height: 8),
              Text(
                '$followers followers',
                style: Theme.of(context).textTheme.bodyLarge,
              ),
              const SizedBox(height: 16),
              _isFollowing
                  ? OutlinedButton(
                      onPressed: _toggleFollow,
                      child: const Text('Following'),
                    )
                  : FilledButton(
                      onPressed: _toggleFollow,
                      child: const Text('Follow'),
                    ),
            ],
          ),
        ),
      ),
    );
  }
}
