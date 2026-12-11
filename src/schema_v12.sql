ALTER TABLE goals ADD COLUMN description TEXT NOT NULL DEFAULT '';
ALTER TABLE goals ADD COLUMN category TEXT NOT NULL DEFAULT '';
ALTER TABLE goals ADD COLUMN priority INTEGER NOT NULL DEFAULT 1 CHECK(priority BETWEEN 0 AND 2);
ALTER TABLE goals ADD COLUMN primary_goal INTEGER NOT NULL DEFAULT 0 CHECK(primary_goal IN (0,1));
ALTER TABLE goals ADD COLUMN desired_date TEXT;
ALTER TABLE goals ADD COLUMN archived INTEGER NOT NULL DEFAULT 0 CHECK(archived IN (0,1));
ALTER TABLE goals ADD COLUMN completed_at INTEGER;
UPDATE goals SET completed_at=(SELECT date FROM entries WHERE id=goals.purchase_entry) WHERE purchase_entry IS NOT NULL;
CREATE UNIQUE INDEX one_main_goal_per_server ON goals(server)
WHERE primary_goal=1 AND archived=0 AND purchase_entry IS NULL;
INSERT INTO sync_queue(entity,id,generation) SELECT 'goals',id,1 FROM goals WHERE 1
ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
PRAGMA user_version = 12;
