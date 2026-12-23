-- The same schema as every Order Studio 2.x version: databases can be opened by both.
CREATE TABLE IF NOT EXISTS clients (
  id INTEGER PRIMARY KEY AUTOINCREMENT, full_name TEXT NOT NULL, company_name TEXT, phone TEXT, email TEXT, address TEXT,
  photo_url TEXT, status TEXT DEFAULT 'Active', folder_path TEXT, facebook TEXT, instagram TEXT, linkedin TEXT, twitter TEXT,
  tiktok TEXT, youtube TEXT, website TEXT, notes TEXT, created_at DATETIME DEFAULT CURRENT_TIMESTAMP, updated_at DATETIME DEFAULT CURRENT_TIMESTAMP);
CREATE TABLE IF NOT EXISTS projects (
  id INTEGER PRIMARY KEY AUTOINCREMENT, client_id INTEGER NOT NULL, title TEXT NOT NULL, description TEXT, type TEXT, price REAL DEFAULT 0,
  start_date DATE, deadline DATE, status TEXT DEFAULT 'Active', image_url TEXT, notes TEXT, priority TEXT DEFAULT 'Medium',
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP, updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  FOREIGN KEY (client_id) REFERENCES clients(id) ON DELETE CASCADE);
CREATE TABLE IF NOT EXISTS project_links (
  id INTEGER PRIMARY KEY AUTOINCREMENT, project_id INTEGER NOT NULL, name TEXT NOT NULL, url TEXT NOT NULL,
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP, FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE);
CREATE TABLE IF NOT EXISTS project_files (
  id INTEGER PRIMARY KEY AUTOINCREMENT, project_id INTEGER NOT NULL, name TEXT NOT NULL, file_path TEXT NOT NULL, file_size INTEGER,
  file_type TEXT, created_at DATETIME DEFAULT CURRENT_TIMESTAMP, FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE);
CREATE TABLE IF NOT EXISTS tasks (
  id INTEGER PRIMARY KEY AUTOINCREMENT, project_id INTEGER NOT NULL, title TEXT NOT NULL, description TEXT, due_date DATE,
  completed INTEGER DEFAULT 0, priority TEXT DEFAULT 'Medium', created_at DATETIME DEFAULT CURRENT_TIMESTAMP, updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE);
CREATE TABLE IF NOT EXISTS custom_sorts (
  id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, project_order TEXT NOT NULL, created_at DATETIME DEFAULT CURRENT_TIMESTAMP, updated_at DATETIME DEFAULT CURRENT_TIMESTAMP);
CREATE TABLE IF NOT EXISTS client_custom_sorts (
  id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, client_order TEXT NOT NULL, created_at DATETIME DEFAULT CURRENT_TIMESTAMP, updated_at DATETIME DEFAULT CURRENT_TIMESTAMP);
CREATE TABLE IF NOT EXISTS toolbar_configs (
  id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, config TEXT NOT NULL, created_at DATETIME DEFAULT CURRENT_TIMESTAMP, updated_at DATETIME DEFAULT CURRENT_TIMESTAMP);
CREATE TABLE IF NOT EXISTS payments (
  id INTEGER PRIMARY KEY AUTOINCREMENT, project_id INTEGER NOT NULL, amount REAL NOT NULL, status TEXT DEFAULT 'Pending', payment_date DATE, notes TEXT,
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP, updated_at DATETIME DEFAULT CURRENT_TIMESTAMP, FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE);

-- Quick notes: tags = JSON [{kind:'client'|'project'|'task', id}]
CREATE TABLE IF NOT EXISTS notes (
  id INTEGER PRIMARY KEY AUTOINCREMENT, content TEXT NOT NULL DEFAULT '', color TEXT DEFAULT 'default', important INTEGER DEFAULT 0,
  pinned INTEGER DEFAULT 0, tags TEXT DEFAULT '[]', created_at DATETIME DEFAULT CURRENT_TIMESTAMP, updated_at DATETIME DEFAULT CURRENT_TIMESTAMP);

-- Kanban boards (Trello-style)
CREATE TABLE IF NOT EXISTS boards (
  id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL, description TEXT, color TEXT DEFAULT 'indigo', project_id INTEGER,
  position INTEGER DEFAULT 0, starred INTEGER DEFAULT 0, created_at DATETIME DEFAULT CURRENT_TIMESTAMP, updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE SET NULL);
CREATE TABLE IF NOT EXISTS board_lists (
  id INTEGER PRIMARY KEY AUTOINCREMENT, board_id INTEGER NOT NULL, title TEXT NOT NULL, position INTEGER DEFAULT 0,
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP, FOREIGN KEY (board_id) REFERENCES boards(id) ON DELETE CASCADE);
CREATE TABLE IF NOT EXISTS board_cards (
  id INTEGER PRIMARY KEY AUTOINCREMENT, list_id INTEGER NOT NULL, title TEXT NOT NULL, description TEXT, labels TEXT DEFAULT '[]',
  checklist TEXT DEFAULT '[]', due_date DATE, cover TEXT, client_id INTEGER, done INTEGER DEFAULT 0, position INTEGER DEFAULT 0,
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP, updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  FOREIGN KEY (list_id) REFERENCES board_lists(id) ON DELETE CASCADE, FOREIGN KEY (client_id) REFERENCES clients(id) ON DELETE SET NULL);

-- Invoices: items = JSON [{ref, description, details, qty, unit, price, tva}]
CREATE TABLE IF NOT EXISTS invoices (
  id INTEGER PRIMARY KEY AUTOINCREMENT, number TEXT NOT NULL, client_id INTEGER, project_id INTEGER, date DATE, due_date DATE,
  status TEXT DEFAULT 'Draft', currency TEXT DEFAULT 'DT', decimals INTEGER DEFAULT 3, items TEXT DEFAULT '[]', notes TEXT,
  stamp INTEGER DEFAULT 1, signature INTEGER DEFAULT 1, language TEXT DEFAULT 'fr', payment_id INTEGER,
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP, updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  FOREIGN KEY (client_id) REFERENCES clients(id) ON DELETE SET NULL, FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE SET NULL);

-- App settings shared by the UI, PDF export and the MCP server (key → JSON)
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT);

-- Content creators: videos / posts through their pipeline
CREATE TABLE IF NOT EXISTS content_items (
  id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL, description TEXT, platforms TEXT DEFAULT '[]', format TEXT,
  stage TEXT DEFAULT 'Idea', publish_date DATE, url TEXT, folder_path TEXT, cover_url TEXT, client_id INTEGER, deal_amount REAL DEFAULT 0,
  views INTEGER DEFAULT 0, likes INTEGER DEFAULT 0, comments INTEGER DEFAULT 0, notes TEXT, position INTEGER DEFAULT 0,
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP, updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  FOREIGN KEY (client_id) REFERENCES clients(id) ON DELETE SET NULL);

-- Small business: products, orders (sales) and purchases / expenses
CREATE TABLE IF NOT EXISTS products (
  id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, sku TEXT, category TEXT, price REAL DEFAULT 0, cost REAL DEFAULT 0,
  stock INTEGER DEFAULT 0, low_stock INTEGER DEFAULT 3, image_url TEXT, folder_path TEXT, description TEXT, active INTEGER DEFAULT 1,
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP, updated_at DATETIME DEFAULT CURRENT_TIMESTAMP);
CREATE TABLE IF NOT EXISTS orders (
  id INTEGER PRIMARY KEY AUTOINCREMENT, number TEXT, client_id INTEGER, customer_name TEXT, phone TEXT, address TEXT, channel TEXT DEFAULT 'Facebook',
  items TEXT DEFAULT '[]', shipping REAL DEFAULT 0, discount REAL DEFAULT 0, status TEXT DEFAULT 'New', date DATE, notes TEXT,
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP, updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  FOREIGN KEY (client_id) REFERENCES clients(id) ON DELETE SET NULL);
CREATE TABLE IF NOT EXISTS expenses (
  id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL, supplier TEXT, category TEXT, amount REAL DEFAULT 0, date DATE,
  product_id INTEGER, qty INTEGER DEFAULT 0, notes TEXT, created_at DATETIME DEFAULT CURRENT_TIMESTAMP, updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  FOREIGN KEY (product_id) REFERENCES products(id) ON DELETE SET NULL);

CREATE INDEX IF NOT EXISTS idx_projects_client ON projects(client_id);
CREATE INDEX IF NOT EXISTS idx_tasks_project ON tasks(project_id);
CREATE INDEX IF NOT EXISTS idx_payments_project ON payments(project_id);
CREATE INDEX IF NOT EXISTS idx_lists_board ON board_lists(board_id);
CREATE INDEX IF NOT EXISTS idx_cards_list ON board_cards(list_id);
