INSERT INTO sync_queue(entity,id,generation) SELECT 'goals',id,1 FROM goals;
INSERT INTO sync_queue(entity,id,generation) SELECT 'trades',id,1 FROM trades;
INSERT INTO sync_queue(entity,id,generation) SELECT 'farmSessions',id,1 FROM farm_sessions;
INSERT INTO sync_queue(entity,id,generation) SELECT 'accounts',account,1 FROM deposit_terms WHERE 1
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;

CREATE TRIGGER sync_deposit_add AFTER INSERT ON deposit_terms BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES ('accounts',NEW.account,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

CREATE TRIGGER sync_deposit_change AFTER UPDATE ON deposit_terms
WHEN NEW.rate_bps<>OLD.rate_bps OR NEW.period_days<>OLD.period_days
    OR NEW.compound<>OLD.compound OR NEW.opened<>OLD.opened
BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES ('accounts',NEW.account,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

CREATE TRIGGER sync_goal_add AFTER INSERT ON goals BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES ('goals',NEW.id,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

CREATE TRIGGER sync_goal_change AFTER UPDATE ON goals BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES ('goals',NEW.id,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

CREATE TRIGGER sync_trade_add AFTER INSERT ON trades BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES ('trades',NEW.id,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

CREATE TRIGGER sync_trade_change AFTER UPDATE ON trades BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES ('trades',NEW.id,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

CREATE TRIGGER sync_trade_cost_add AFTER INSERT ON trade_costs BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES ('trades',NEW.trade,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

CREATE TRIGGER sync_trade_cost_remove AFTER DELETE ON trade_costs BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES ('trades',OLD.trade,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

CREATE TRIGGER sync_farm_add AFTER INSERT ON farm_sessions BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES ('farmSessions',NEW.id,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

CREATE TRIGGER sync_farm_change AFTER UPDATE ON farm_sessions BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES ('farmSessions',NEW.id,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

CREATE TRIGGER sync_farm_entry_add AFTER INSERT ON farm_entries BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES ('farmSessions',NEW.session,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

CREATE TRIGGER sync_farm_entry_remove AFTER DELETE ON farm_entries BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES ('farmSessions',OLD.session,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

PRAGMA user_version = 9;
